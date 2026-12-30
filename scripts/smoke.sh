#!/usr/bin/env bash
# The deployment smoke test of Slice 5: the image of the Dockerfile, deployed by the manifests
# of deploy/kubernetes on the kind cluster of this machine, answers /readyz, and holds the two
# scenarios of spec http-api, "Single read-only container" (docs/reference/harness.md, "Deployment
# smoke test").
#
#   scripts/smoke.sh        or: mise run smoke
#
# It builds two images (scripts/image.sh): `target`, and a stand-in catalog that is test only,
# the mock catalog of the integration tests serving fixtures/backstage/star. It starts the kind cluster
# when there is none (scripts/kind.sh up), copies the images into its node, and applies
# deploy/smoke to a namespace of its own, `target-smoke`, with a Secret whose two tokens are
# generated for the run: in memory, in the Secret, in no file, and never printed.
#
# Then, one line per check:
#
#   "Empty volume, then restart": on an empty volume and before any catalog answers,
#   /healthz is 200 and /readyz 503; once the stand-in catalog serves `star`, /readyz is 200
#   and /api/v1/targets answers from the `star` snapshot; after a restart of the pod on the
#   same volume, the catalog gone, /readyz is 200 again on the same snapshot id.
#
#   "Nothing written outside the data directory": every file the container can see outside
#   its data directory, /proc and /sys is listed from the node, with its size, time and
#   digest, before the first ingest and again after an ingest, a refresh and a request to
#   every route of the OpenAPI document: the two listings are equal. A refused write leaves
#   nothing to list, so the same is done to a second pod of the same image and arguments
#   whose root filesystem is writable: had the service tried to write anywhere else, that
#   pod would show it.
#
# Everything it made is removed on every exit: the port-forwards by their process ids, the
# namespace, the images from the node, and the cluster itself when the script created it (a
# node it found stopped is stopped again). SMOKE_KEEP=1 keeps the namespace, the cluster and
# the temporary directory with the logs. The two images stay in Docker on this machine.
#
# Needs: docker with its daemon running, kind, kubectl, jq, curl. Not part of `mise run check`.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd -P)"
repo="$(dirname "$here")"
cluster="${KIND_CLUSTER:-target}"
context="kind-$cluster"
namespace="target-smoke" # the namespace of deploy/smoke/kustomization.yaml
image="target:smoke"     # the tags of deploy/smoke
mock_image="target-mock-catalog:smoke"
timeout="${SMOKE_TIMEOUT:-180}" # seconds, for each wait
star="resource:default/h"       # the hub of fixtures/backstage/star

work="$(mktemp -d "${TMPDIR:-/tmp}/target-smoke.XXXXXX")"
mkdir "$work/logs"
forward_pids=()
checks=0
cluster_before=""    # absent, stopped or running, once looked at
namespace_made=""    # set once this script has created the namespace
images_loaded=""     # set once this script has copied its images into the node
api_token=""
catalog_token=""

k() { kubectl --context "$context" --namespace "$namespace" "$@"; }

# Removes the lines that hold a token from what is about to be printed.
without_tokens() {
  if [[ -n "$api_token" ]]; then grep -vF -e "$api_token" -e "$catalog_token" || true; else cat; fi
}

cleanup() {
  status=$?
  trap - EXIT INT TERM
  for forward_pid in "${forward_pids[@]}"; do
    kill -TERM "$forward_pid" 2>/dev/null || true
    wait "$forward_pid" 2>/dev/null || true
  done
  if [[ "$status" != 0 && -n "$namespace_made" ]]; then
    {
      echo "smoke: the pods and the last events of $namespace:"
      k get pods --output wide 2>&1 || true
      k get events --sort-by=.lastTimestamp 2>&1 | tail -n 15 || true
    } | without_tokens >&2
  fi
  if [[ "${SMOKE_KEEP:-}" == 1 ]]; then
    echo "smoke: kept the namespace $namespace of the cluster $cluster, and $work" >&2
    echo "smoke: remove them with: kubectl --context $context delete namespace $namespace" >&2
  else
    if [[ -n "$namespace_made" ]]; then
      k delete namespace "$namespace" --wait --timeout=120s >/dev/null 2>&1 || {
        echo "smoke: the namespace $namespace could not be deleted" >&2
        status=1
      }
    fi
    case "$cluster_before" in
      absent)
        "$here/kind.sh" down >/dev/null 2>&1 || {
          echo "smoke: the cluster $cluster could not be deleted" >&2
          status=1
        }
        ;;
      stopped | running)
        if [[ -n "$images_loaded" ]]; then
          for node in $(kind get nodes --name "$cluster" 2>/dev/null); do
            docker exec "$node" ctr --namespace k8s.io images rm \
              "docker.io/library/$image" "docker.io/library/$mock_image" >/dev/null 2>&1 || true
          done
        fi
        if [[ "$cluster_before" == stopped ]]; then
          # shellcheck disable=SC2046 # one node name per word
          docker stop $(kind get nodes --name "$cluster") >/dev/null 2>&1 || true
        fi
        ;;
    esac
    rm -rf "$work"
    if [[ -n "$cluster_before" && "$status" == 0 ]]; then
      case "$cluster_before" in
        absent) echo "smoke: the namespace and the cluster it created are deleted" ;;
        stopped) echo "smoke: the namespace is deleted, its images are out of the node, the cluster is stopped as it was found" ;;
        running) echo "smoke: the namespace is deleted and its images are out of the node; the cluster runs as it was found" ;;
      esac
    fi
  fi
  exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

ok() {
  checks=$((checks + 1))
  echo "ok   $checks - $1"
}

fail() {
  echo "FAIL - $1" >&2
  shift
  # What was seen, for the reader of the log. Never a token.
  for line in "$@"; do echo "       $line" | without_tokens >&2; done
  exit 1
}

# --- Helpers -------------------------------------------------------------------------------

# The name of the pod of an application that is not being deleted; nothing when there is none.
pod_of() {
  k get pods --selector "app.kubernetes.io/name=$1" --output json |
    jq -r '[.items[] | select(.metadata.deletionTimestamp == null)][0].metadata.name // empty'
}

# Waits until `$2...` succeeds, `$timeout` seconds at most; `$1` says what was waited for.
wait_until() {
  local what="$1" deadline=$((SECONDS + timeout))
  shift
  until "$@"; do
    if ((SECONDS >= deadline)); then fail "$what" "not after $timeout s"; fi
    sleep 1
  done
}

# Waits for the pod of an application to run its container, and prints its name.
running_pod() {
  local application="$1" pod="" phase deadline=$((SECONDS + timeout))
  while :; do
    pod="$(pod_of "$application")"
    if [[ -n "$pod" ]]; then
      phase="$(k get pod "$pod" --output jsonpath='{.status.containerStatuses[0].state.running.startedAt}' 2>/dev/null || true)"
      if [[ -n "$phase" ]]; then break; fi
    fi
    if ((SECONDS >= deadline)); then
      fail "the pod of $application starts" "not after $timeout s" "$(k describe pods --selector "app.kubernetes.io/name=$application" 2>&1 | tail -n 20)"
    fi
    sleep 1
  done
  echo "$pod"
}

# Forwards a free local port to port 8080 of a pod, and sets `forwarded` to its address.
forwarded=""
forward() {
  local pod="$1" log deadline=$((SECONDS + 30)) port=""
  log="$work/logs/port-forward-$pod-${#forward_pids[@]}.log"
  kubectl --context "$context" --namespace "$namespace" port-forward --address 127.0.0.1 "pod/$pod" :8080 >"$log" 2>&1 &
  forward_pids+=($!)
  until [[ -n "$port" ]]; do
    port="$(grep -m1 -oE 'Forwarding from 127\.0\.0\.1:[0-9]+' "$log" | grep -oE '[0-9]+$' || true)"
    if ((SECONDS >= deadline)); then fail "a port is forwarded to $pod" "$(cat "$log")"; fi
    [[ -n "$port" ]] || sleep 0.2
  done
  forwarded="http://127.0.0.1:$port"
}

# The status of a GET; the body goes to $work/body. `token` as second argument sends the API token.
get() {
  local url="$1"
  if [[ "${2:-}" == token ]]; then
    curl --silent --max-time 30 --output "$work/body" --write-out '%{http_code}' --header @- "$url" \
      <<<"Authorization: Bearer $api_token" || true
  else
    curl --silent --max-time 30 --output "$work/body" --write-out '%{http_code}' "$url" || true
  fi
}

# The node a pod runs on (in kind, a container of that name) and the process id of its
# container there: `node` and `pid`.
node=""
pid=""
locate() {
  local pod="$1" container
  node="$(k get pod "$pod" --output jsonpath='{.spec.nodeName}')"
  container="$(k get pod "$pod" --output jsonpath='{.status.containerStatuses[0].containerID}')"
  pid="$(docker exec "$node" crictl inspect --output go-template --template '{{.info.pid}}' "${container#containerd://}")"
  [[ "$pid" =~ ^[0-9]+$ ]] || fail "the process of $pod is found on $node" "crictl answered: $pid"
}

# Every file the container of a pod sees outside its data directory, /proc and /sys, read from
# the node through the root of its process: type, mode, owner, size, modification time and
# digest of a file; mode, owner and modification time of a directory, which changes when a
# name is added to it or removed; type, mode and owner of anything else.
listing() {
  locate "$1"
  docker exec -i "$node" sh -s -- "$pid" <<'SH' | LC_ALL=C sort
cd "/proc/$1/root" || exit 1
find . \( -path ./proc -o -path ./sys -o -path ./data \) -prune \
  -o -type f -printf 'file %m %U:%G %s %T@ %p\n' -exec sha256sum {} \; \
  -o -type d -printf 'dir %m %U:%G %T@ %p\n' \
  -o -printf 'other %y %m %U:%G %p\n'
SH
}

# The JSON records of the log of a pod, one per line.
records() { k logs "$1" 2>/dev/null | jq -cR 'fromjson? // empty'; }

# Whether the log of a pod holds a record that jq filter `$2` selects.
logged() { [[ -n "$(records "$1" | jq -c "select($2)" | head -n 1)" ]]; }

# Whether a pod answers /readyz with 200 through the forwarded port.
ready() { [[ "$(get "$forwarded/readyz")" == 200 ]]; }

# --- Preparation ---------------------------------------------------------------------------

for tool in docker kind kubectl jq curl; do
  command -v "$tool" >/dev/null || {
    echo "smoke: $tool is not on PATH" >&2
    exit 1
  }
done
docker version --format '{{.Server.Version}}' >/dev/null 2>&1 || {
  echo "smoke: the Docker daemon does not answer" >&2
  exit 1
}

# Throwaway tokens, new at every run.
api_token="smoke-api-$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"
catalog_token="smoke-catalog-$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')"

# --- The images ----------------------------------------------------------------------------

"$here/image.sh" target "$image" >"$work/logs/image.log" 2>&1 ||
  fail "the image of target is built" "$(tail -n 20 "$work/logs/image.log")"
"$here/image.sh" mock-catalog "$mock_image" >"$work/logs/mock-image.log" 2>&1 ||
  fail "the image of the stand-in catalog is built" "$(tail -n 20 "$work/logs/mock-image.log")"
size="$(docker image inspect "$image" --format '{{.Size}}')"
ok "the image is built: $image, $((size / 1000)) kB"

# What the image is: its user, and every file in it. Docker adds empty /dev, /proc, /sys and
# /etc files to a container it creates; they are not in the image.
user="$(docker image inspect "$image" --format '{{.Config.User}}')"
[[ "$user" =~ ^[1-9][0-9]*(:[1-9][0-9]*)?$ ]] || fail "the image runs as a user that is not root" "its user: ${user:-none, so root}"
created="$(docker create "$image")"
files="$(docker export "$created" | tar --list --verbose | awk '$3 > 0 {print $NF}' | LC_ALL=C sort | tr '\n' ' ')"
docker rm --volumes "$created" >/dev/null
[[ "$files" == "etc/ssl/certs/ca-certificates.crt usr/local/bin/target " ]] ||
  fail "the image holds one binary and the CA bundle" "its files that are not empty: $files"
ok "the image holds one binary and the CA bundle, and runs as $user"

# The id of the `star` snapshot, from the image itself, on a read-only root filesystem: the
# same entities give the same id from a file and from a catalog (docs/explanation/decisions/0005-snapshot-files.md).
star_id="$(docker run --rm --read-only --network none --memory 512m \
  --volume "$repo/fixtures/backstage/star:/fixture:ro" "$image" ingest --from-file /fixture 2>"$work/logs/ingest.log" |
  sed -n 's/^snapshot //p')"
[[ "$star_id" =~ ^[0-9a-f]{64}$ ]] || fail "the image ingests fixtures/backstage/star" "$(cat "$work/logs/ingest.log")"
ok "the image ingests fixtures/backstage/star on a read-only root filesystem: snapshot ${star_id:0:12}"

# --- The cluster ---------------------------------------------------------------------------

if ! grep -qx "$cluster" <<<"$(kind get clusters 2>/dev/null)"; then
  cluster_before=absent
elif [[ "$(docker inspect --format '{{.State.Running}}' "$(kind get nodes --name "$cluster" | head -n 1)" 2>/dev/null)" == true ]]; then
  cluster_before=running
else
  cluster_before=stopped
fi
"$here/kind.sh" up >"$work/logs/kind.log" 2>&1 || fail "the kind cluster starts" "$(tail -n 20 "$work/logs/kind.log")"
if k get namespace "$namespace" >/dev/null 2>&1; then
  fail "the namespace $namespace is free" "it exists, from a run that kept it: kubectl --context $context delete namespace $namespace"
fi
images_loaded=1
"$here/kind.sh" load "$image" "$mock_image" >>"$work/logs/kind.log" 2>&1 ||
  fail "the images are copied into the node" "$(tail -n 20 "$work/logs/kind.log")"
ok "the cluster $cluster is up (it was $cluster_before) and holds the two images"

# --- The deployment ------------------------------------------------------------------------

namespace_made=1
kubectl --context "$context" create namespace "$namespace" >/dev/null
k create configmap mock-catalog-entities --from-file="entities.yaml=$repo/fixtures/backstage/star/entities.yaml" >/dev/null
# The tokens reach kubectl on its standard input: on no command line, in no file.
k create secret generic target --from-env-file=/dev/stdin >/dev/null <<SECRET
TARGET_API_TOKEN=$api_token
TARGET_CATALOG_TOKEN=$catalog_token
SECRET
k apply --kustomize "$repo/deploy/smoke" >"$work/logs/apply.log" 2>&1 ||
  fail "the manifests of deploy/smoke are applied" "$(cat "$work/logs/apply.log")"

# The control of "no write was attempted and refused": the same Deployment, as the cluster
# holds it, with a root filesystem it may write to and a volume of its own.
k get deployment target --output json | jq '
  del(.status, .metadata.uid, .metadata.resourceVersion, .metadata.creationTimestamp,
      .metadata.generation, .metadata.annotations, .metadata.managedFields)
  | .metadata.name = "target-writable"
  | .metadata.labels["app.kubernetes.io/name"] = "target-writable"
  | .spec.selector.matchLabels["app.kubernetes.io/name"] = "target-writable"
  | .spec.template.metadata.labels["app.kubernetes.io/name"] = "target-writable"
  | .spec.template.spec.containers[0].securityContext.readOnlyRootFilesystem = false
  | .spec.template.spec.volumes = [{name: "data", emptyDir: {}}]' |
  k apply --filename - >>"$work/logs/apply.log" 2>&1 ||
  fail "the control with a writable root filesystem is applied" "$(cat "$work/logs/apply.log")"

pod="$(running_pod target)"
control="$(running_pod target-writable)"
ok "the manifests are applied to the namespace $namespace: the pod $pod runs"

# What the manifests promise, read from the process itself on the node.
locate "$pod"
facts="$(
  docker exec -i "$node" sh -s -- "$pid" <<'SH'
grep -E '^(Uid|Gid|CapEff|NoNewPrivs):' "/proc/$1/status"
awk '$5 == "/" {print "Root: " $6} $5 == "/data" {print "Data: " $6}' "/proc/$1/mountinfo"
echo "Processes: $(ls "/proc/$1/root/proc" | grep -c '^[0-9]')"
SH
)"
fact() { awk -v key="$1:" '$1 == key {print $2}' <<<"$facts"; }
[[ "$(fact Uid)" =~ ^[1-9][0-9]*$ && "$(fact Gid)" =~ ^[1-9][0-9]*$ ]] ||
  fail "the service runs as a user that is not root" "$facts"
[[ "$(fact CapEff)" =~ ^0+$ && "$(fact NoNewPrivs)" == 1 ]] ||
  fail "the service holds no capability and cannot gain a privilege" "$facts"
[[ "$(fact Root)" == ro* && "$(fact Data)" == rw* ]] ||
  fail "the root filesystem is read-only and the data directory writable" "$facts"
[[ "$(fact Processes)" == 1 ]] || fail "the container runs one process" "$facts"
ok "one process, user $(fact Uid), group $(fact Gid), no capability, no new privilege; / is mounted read-only, /data read-write"

# --- Empty volume, then restart: before the first ingest -------------------------------------

forward "$pod"
service="$forwarded"
forward "$control"
control_service="$forwarded"

forwarded="$service"
wait_until "the service answers /healthz" eval '[[ "$(get "$service/healthz")" == 200 ]]'
[[ "$(get "$service/readyz")" == 503 ]] || fail "/readyz is 503 before the first ingest" "status $(get "$service/readyz")"
[[ "$(get "$service/api/v1/targets")" == 401 ]] || fail "the API refuses a request without the token" "status $(get "$service/api/v1/targets")"
[[ "$(get "$service/api/v1/targets" token)" == 503 ]] ||
  fail "the API has no snapshot before the first ingest" "status $(get "$service/api/v1/targets" token)"
logged "$pod" '.message == "the data directory holds no snapshot: not ready"' ||
  fail "the service started on an empty data directory" "$(k logs "$pod" | tail -n 5)"
ok "empty volume, no catalog yet: /healthz 200, /readyz 503, the API 401 without the token and 503 with it"

wait_until "the control answers /healthz" eval '[[ "$(get "$control_service/healthz")" == 200 ]]'
listing "$pod" >"$work/before"
listing "$control" >"$work/control-before"
[[ -s "$work/before" && -s "$work/control-before" ]] || fail "the files of the two containers are listed from the node"

# --- The catalog arrives ---------------------------------------------------------------------

k scale deployment mock-catalog --replicas 1 >/dev/null
k rollout status deployment/target --timeout "${timeout}s" >/dev/null 2>&1 ||
  fail "the pod becomes ready once the catalog answers" "$(k logs "$pod" | tail -n 10)"
[[ "$(pod_of target)" == "$pod" ]] || fail "the pod was not replaced meanwhile" "now $(pod_of target)"
[[ "$(get "$service/readyz")" == 200 ]] || fail "/readyz is 200 after the first ingest" "status $(get "$service/readyz")"
ok "the first ingest succeeded: /readyz went from 503 to 200, and the readiness probe of the pod passes"

# Every route of the OpenAPI document, once, with the token; and the two probes.
query_of() {
  case "$1" in
    /api/v1/coverage | /api/v1/graph/overview | /api/v1/openapi.json | /api/v1/snapshots | /api/v1/targets) echo "" ;;
    /api/v1/dossier | /api/v1/proposal) echo "ref=$star" ;;
    /api/v1/graph/neighborhood) echo "ref=$star&depth=2" ;;
    /api/v1/graph/path) echo "from=component:default/s1&to=$star" ;;
    /api/v1/snapshots/diff) echo "from=$star_id&to=$star_id" ;;
    /api/v1/whatif) echo "remove=$star" ;;
    *) return 1 ;;
  esac
}

# The requests of "Nothing written outside the data directory" on one pod: the snapshot it
# serves, a refresh, every endpoint. `$1` the pod, `$2` its forwarded address.
exercise() {
  local pod="$1" address="$2" status served route query routes count=0
  forwarded="$address"
  wait_until "$pod is ready" ready
  status="$(get "$address/api/v1/targets" token)"
  served="$(jq -r '.snapshot.id' "$work/body" 2>/dev/null || true)"
  [[ "$status" == 200 && "$served" == "$star_id" ]] ||
    fail "$pod answers /api/v1/targets from the star snapshot" "status $status, snapshot ${served:-none}, expected $star_id"
  jq -e --arg ref "$star" '.data.targets | map(.ref) | index($ref) != null' "$work/body" >/dev/null ||
    fail "the targets of $pod hold $star"
  # A refresh after the ingest: the catalog is read again and found unchanged.
  wait_until "$pod refreshes" logged "$pod" '.outcome == "unchanged"'
  [[ "$(get "$address/api/v1/openapi.json" token)" == 200 ]] || fail "$pod serves its OpenAPI document"
  routes="$(jq -r '.paths | keys[]' "$work/body")"
  for route in /healthz /readyz $routes; do
    case "$route" in
      /healthz | /readyz) status="$(get "$address$route")" ;;
      *)
        query="$(query_of "$route")" || fail "the smoke test knows a query for every route" "none for $route: add it to query_of"
        status="$(get "$address$route?$query" token)"
        ;;
    esac
    [[ "$status" == 200 ]] || fail "$pod answers $route" "status $status" "$(head -c 400 "$work/body")"
    count=$((count + 1))
  done
  exercised="$count"
}
exercised=0

exercise "$pod" "$service"
ok "the pod serves the star snapshot ${star_id:0:12} read from the stand-in catalog, refreshed once more, and answered 200 on $exercised endpoints"
exercise "$control" "$control_service"

# --- Nothing written outside the data directory ----------------------------------------------

listing "$pod" >"$work/after"
listing "$control" >"$work/control-after"
cmp --silent "$work/before" "$work/after" ||
  fail "no file outside the data directory was created or changed" "$(diff "$work/before" "$work/after" | head -n 20)"
locate "$pod"
stored="$(docker exec "$node" sh -c "find /proc/$pid/root/data -type f | wc -l")"
[[ "$stored" -ge 1 ]] || fail "the snapshot is stored under the data directory" "$stored files there"
ok "after an ingest, a refresh and every endpoint: the $(grep -c '' "$work/after") entries outside /data are what they were (size, time, digest); /data holds $stored files"

cmp --silent "$work/control-before" "$work/control-after" ||
  fail "with a writable root filesystem, nothing is written outside the data directory" "$(diff "$work/control-before" "$work/control-after" | head -n 20)"
k logs "$pod" >"$work/logs/pod.log" 2>&1
k logs "$control" >"$work/logs/control.log" 2>&1
if grep -i -E 'read-only file system|permission denied' "$work/logs/pod.log" >"$work/refused"; then
  fail "no write was refused" "$(head -n 5 "$work/refused")"
fi
ok "no write to the root filesystem was attempted: the same image and arguments on a writable root filesystem changed nothing outside /data either, and the log reports no refusal"

# --- Empty volume, then restart: the restart -------------------------------------------------

k scale deployment mock-catalog --replicas 0 >/dev/null
wait_until "the stand-in catalog is gone" eval '[[ -z "$(k get pods --selector app.kubernetes.io/name=mock-catalog --output name)" ]]'
k delete pod "$pod" --wait --timeout "${timeout}s" >/dev/null
k rollout status deployment/target --timeout "${timeout}s" >/dev/null 2>&1 ||
  fail "the new pod becomes ready on the same volume, without a catalog" "$(k logs --selector app.kubernetes.io/name=target | tail -n 10)"
restarted="$(running_pod target)"
[[ "$restarted" != "$pod" ]] || fail "the pod was replaced" "still $pod"
forward "$restarted"
service="$forwarded"
wait_until "$restarted is ready" ready
status="$(get "$service/api/v1/targets" token)"
served="$(jq -r '.snapshot.id' "$work/body" 2>/dev/null || true)"
[[ "$status" == 200 && "$served" == "$star_id" ]] ||
  fail "after the restart the same snapshot is served" "status $status, snapshot ${served:-none}, expected $star_id"
logged "$restarted" '.message == "serving the latest stored snapshot"' ||
  fail "the snapshot came from the volume" "$(k logs "$restarted" | tail -n 5)"
if logged "$restarted" '.outcome == "promoted" or .outcome == "unchanged"'; then
  fail "no catalog was read after the restart" "$(k logs "$restarted" | tail -n 5)"
fi
ok "restarted as $restarted on the same volume, the catalog gone: /readyz 200, /api/v1/targets answers the same snapshot ${star_id:0:12}"

# --- The tokens ------------------------------------------------------------------------------

k logs "$restarted" >"$work/logs/restarted.log" 2>&1
k logs "$control" >"$work/logs/control.log" 2>&1
leaks="$(grep -rlF -e "$api_token" -e "$catalog_token" "$work" 2>/dev/null || true)"
[[ -z "$leaks" ]] || fail "the tokens occur in no log and no output of the run" "found in:" "$leaks"
locate "$restarted"
# The two tokens go to grep on its standard input, as patterns.
leaks="$(printf '%s\n%s\n' "$api_token" "$catalog_token" |
  docker exec -i "$node" sh -c "grep -rlF -f /dev/stdin /proc/$pid/root/data" || true)"
[[ -z "$leaks" ]] || fail "the tokens occur in no file of the data directory" "found in:" "$leaks"
manifests="$(kubectl kustomize "$repo/deploy/smoke")"
if grep -qE 'kind: Secret' <<<"$manifests"; then
  fail "no manifest holds a Secret" "deploy/ declares one"
fi
ok "the tokens occur in no log of a pod, no output of the run and no file of the data directory; no manifest holds a Secret"

echo "smoke: $checks checks passed, $image on the kind cluster $cluster"
