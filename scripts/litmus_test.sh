#!/usr/bin/env bash
# The refusals of scripts/litmus.sh, without Docker and without a cluster: kind, docker and
# kubectl are stand-ins that record how they are called. Spec litmus-export, "Harness acts on its
# own kind cluster only", scenario "Another context is current": a command fails before sending
# any request and names the context it would have needed. Then the same of scripts/litmus_run.sh,
# the full run, and that the cluster it created is gone after a failure and an interruption.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd -P)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin" "$work/cache/target-tool/litmus" "$work/home/.kube"
state="$work/cache/target-tool/litmus"

cat >"$work/bin/kind" <<'SH'
#!/usr/bin/env bash
echo "kind $*" >>"$CALLS"
case "$1 $2" in
  "get clusters") [ -z "${CLUSTER:-}" ] || echo "$CLUSTER" ;;
  "get kubeconfig") [ -n "${LIVE:-}" ] && echo "    server: $LIVE" ;;
esac
SH
printf '#!/usr/bin/env bash\necho "docker $*" >>"$CALLS"\necho "${NODE:-}"\n' >"$work/bin/docker"
printf '#!/usr/bin/env bash\necho "kubectl $*" >>"$CALLS"\n' >"$work/bin/kubectl"
chmod +x "$work/bin/"*
# Another context is current on this machine.
printf 'current-context: production\n' >"$work/home/.kube/config"

# refuses WHAT COMMAND [VAR=value...]: the command fails, names the context, and neither kubectl
# nor a kind or docker command that changes anything was called.
refuses() {
  local what="$1" command="$2" output
  shift 2
  : >"$work/calls"
  if output="$(env PATH="$work/bin:$PATH" HOME="$work/home" XDG_CACHE_HOME="$work/cache" CALLS="$work/calls" "$@" "$here/litmus.sh" "$command" 2>&1)"; then
    echo "litmus_test: $command ran although $what" >&2
    exit 1
  fi
  [[ "$output" == *kind-target-litmus* ]] || { echo "litmus_test: $command, $what: the context is not named: $output" >&2; exit 1; }
  if grep -vE '^(kind get|docker container inspect) ' "$work/calls" >&2; then
    echo "litmus_test: $command, $what: called the above" >&2
    exit 1
  fi
}

for command in install dry-run kubeconfig down; do
  refuses "the cluster does not exist" "$command"
  refuses "only another cluster exists" "$command" CLUSTER=target
done
for command in up install dry-run kubeconfig down; do
  rm -f "$state/kubeconfig" "$state/node"
  refuses "the harness did not create the cluster" "$command" CLUSTER=target-litmus NODE=a LIVE=https://127.0.0.1:1
  echo '    server: https://127.0.0.1:1' >"$state/kubeconfig"
  echo a >"$state/node"
  refuses "the cluster was replaced by another of its name" "$command" CLUSTER=target-litmus NODE=b LIVE=https://127.0.0.1:1
done
for command in install dry-run kubeconfig; do
  refuses "the cluster is stopped" "$command" CLUSTER=target-litmus NODE=a
  refuses "the kubeconfig leads elsewhere" "$command" CLUSTER=target-litmus NODE=a LIVE=https://127.0.0.1:2
done

# The other way round: with the cluster the harness created, the check passes.
env PATH="$work/bin:$PATH" HOME="$work/home" XDG_CACHE_HOME="$work/cache" CALLS="$work/calls" \
  CLUSTER=target-litmus NODE=a LIVE=https://127.0.0.1:1 "$here/litmus.sh" kubeconfig >/dev/null

# kubectl is called in one place, which names the kubeconfig and the context.
calls="$(grep -nE '(^|[^`a-z-])kubectl ' "$here/litmus.sh" | grep -v '^[0-9]*:#')"
[ "$(wc -l <<<"$calls")" = 1 ] && [[ "$calls" == *'kubectl --kubeconfig "$kubeconfig" --context "$context" "$@"'* ]] ||
  { echo "litmus_test: a kubectl command of litmus.sh names no context: $calls" >&2; exit 1; }

# --- scripts/litmus_run.sh, the full run --------------------------------------------------------
# Against a kind that remembers its cluster in $FAKE: the run uses none but the cluster it creates,
# and that one is gone after a failure and after an interruption. The scenario is the same,
# "Another context is current": ~/.kube/config names another one throughout.
mkdir -p "$work/run-bin" "$work/tmp"
cat >"$work/run-bin/kind" <<'SH'
#!/usr/bin/env bash
echo "kind $*" >>"$CALLS"
case "$1 $2" in
  "get clusters") cat "$FAKE/clusters" ;;
  "get kubeconfig") echo "    server: https://127.0.0.1:1" ;;
  "get nodes") echo target-litmus-control-plane ;;
  "create cluster")
    [ "${KUBECONFIG:-}" = "$XDG_CACHE_HOME/target-tool/litmus/kubeconfig" ] || { echo "kind writes to ${KUBECONFIG:-the kubeconfig of the machine}" >>"$CALLS.bad"; }
    echo target-litmus >>"$FAKE/clusters"
    echo "    server: https://127.0.0.1:1" >"$KUBECONFIG"
    [ "${FAIL_AT:-}" != create ] || exit 1
    ;;
  "delete cluster") [ "$*" = "delete cluster --name target-litmus" ] && sed -i '/^target-litmus$/d' "$FAKE/clusters" ;;
esac
SH
cat >"$work/run-bin/docker" <<'SH'
#!/usr/bin/env bash
echo "docker $*" >>"$CALLS"
case "$1 $2" in
  "container inspect") ! grep -qx target-litmus "$FAKE/clusters" || echo the-node ;;
  "image inspect") [ "${FAIL_AT:-}" != install ] || exit 1 ;;
  "pull --quiet") exit 1 ;;
esac
SH
# The first request of the node is answered; with SLOW it takes its time, to be interrupted.
cat >"$work/run-bin/kubectl" <<'SH'
#!/usr/bin/env bash
echo "kubectl $* KUBECONFIG=${KUBECONFIG:-}" >>"$CALLS"
[ -z "${SLOW:-}" ] || { touch "$FAKE/slow"; sleep 2; }
SH
printf '#!/usr/bin/env bash\nif [ "$1" = metadata ]; then echo "{\\"target_directory\\":\\"$FAKE\\"}"; fi\n' >"$work/run-bin/cargo"
# The network namespace is not what this test is about, and a machine can forbid it, as the CI runners
# do: the stand-in runs the command as it is. The real one is checked by each full run, against the API server.
# It is called with an empty environment, so its paths are written in it.
cat >"$work/run-bin/unshare" <<SH
#!/usr/bin/env bash
[ ! -e "$work/fake/no-namespace" ] || { echo "unshare: write failed /proc/self/uid_map: Operation not permitted" >&2; exit 1; }
[ "\$1 \$2 \$3" = "--map-root-user --net --" ] || { echo "unshare \$*" >>"$work/fake/unshare.bad"; exit 1; }
shift 3
exec "\$@"
SH
chmod +x "$work/run-bin/"*
mkdir -p "$work/fake/debug"
printf '#!/bin/sh\necho target 0\n' >"$work/fake/debug/target"
chmod +x "$work/fake/debug/target"

# full_run [VAR=value...]: the run against these stand-ins; sets `output` and `status`.
full_run() {
  : >"$work/calls"
  rm -f "$work/calls.bad" "$work/fake/slow"
  status=0
  output="$(env PATH="$work/run-bin:$PATH" HOME="$work/home" XDG_CACHE_HOME="$work/cache" TMPDIR="$work/tmp" \
    FAKE="$work/fake" CALLS="$work/calls" "$@" "$here/litmus_run.sh" 2>&1)" || status=$?
}
# The cluster is gone, `other` is there, nothing else was deleted, and no call left the harness.
left_nothing() {
  [ "$(cat "$work/fake/clusters")" = other ] || { echo "litmus_test: the full run, $1: clusters left: $(cat "$work/fake/clusters"): $output" >&2; exit 1; }
  if grep -E '^kind delete|^docker (stop|kill|rm|container rm)' "$work/calls" | grep -vx 'kind delete cluster --name target-litmus' >&2; then
    echo "litmus_test: the full run, $1: removed the above" >&2
    exit 1
  fi
  if [ -e "$work/calls.bad" ] || grep '^kubectl ' "$work/calls" | grep -vE -- "--context kind-target-litmus .*KUBECONFIG=$state/kubeconfig$" >&2; then
    echo "litmus_test: the full run, $1: a call names another kubeconfig or context" >&2
    exit 1
  fi
  [ ! -e "$work/fake/unshare.bad" ] || { echo "litmus_test: the full run, $1: $(cat "$work/fake/unshare.bad")" >&2; exit 1; }
  [ -z "$(ls "$work/tmp")" ] || { echo "litmus_test: the full run, $1: left files" >&2; exit 1; }
}
rm -f "$state/kubeconfig" "$state/node"

# A cluster of that name is there, whoever created it: refused, and it stays.
printf 'other\ntarget-litmus\n' >"$work/fake/clusters"
full_run
[ "$status" = 1 ] && [[ "$output" == *kind-target-litmus* ]] && [ "$(cat "$work/calls")" = "kind get clusters" ] &&
  [ "$(cat "$work/fake/clusters")" = "$(printf 'other\ntarget-litmus')" ] ||
  { echo "litmus_test: the full run took a cluster it did not create: $output" >&2; exit 1; }

echo other >"$work/fake/clusters"
# `target` cannot be cut from the network: refused, before a cluster is created.
touch "$work/fake/no-namespace"
full_run
rm "$work/fake/no-namespace"
[ "$status" = 1 ] && [[ "$output" == *"needs user namespaces"* ]] && ! grep -q '^kind create' "$work/calls" ||
  { echo "litmus_test: the full run went on without a network namespace: $output" >&2; exit 1; }
left_nothing "no network namespace"

for step in create install; do
  full_run FAIL_AT="$step"
  [ "$status" != 0 ] && grep -q '^kind create cluster' "$work/calls" || { echo "litmus_test: the full run did not fail at $step: $output" >&2; exit 1; }
  left_nothing "failed at $step"
done

# Interrupted while the node starts, before the harness has recorded it, then as it is.
for signal in INT TERM; do
  : >"$work/calls"
  rm -f "$work/calls.bad" "$work/fake/slow"
  # In a process group of its own, as a terminal gives it, and with the signal not ignored.
  env PATH="$work/run-bin:$PATH" HOME="$work/home" XDG_CACHE_HOME="$work/cache" TMPDIR="$work/tmp" FAKE="$work/fake" CALLS="$work/calls" SLOW=1 \
    setsid env --default-signal=INT "$here/litmus_run.sh" >"$work/output" 2>&1 &
  run_pid=$!
  for _ in $(seq 100); do [ ! -e "$work/fake/slow" ] || break; sleep 0.1; done
  kill "-$signal" -- "-$run_pid"
  status=0
  wait "$run_pid" || status=$?
  output="$(cat "$work/output")"
  case "$signal" in INT) expected=130 ;; TERM) expected=143 ;; esac
  [ "$status" = "$expected" ] || { echo "litmus_test: SIG$signal ended the full run with $status: $output" >&2; exit 1; }
  left_nothing "SIG$signal"
done
[ "$(cat "$work/home/.kube/config")" = "current-context: production" ] || { echo "litmus_test: the kubeconfig of the machine changed" >&2; exit 1; }

# Every kubectl command of the full run goes through the function that names both.
calls="$(grep -nE '(^|[^`a-z-])kubectl ' "$here/litmus_run.sh" | grep -vE '^[0-9]*: *#' | grep -vE '^[0-9]*:(k\(\) \{ kubectl --namespace|.*kubectl config view|.*/\^kubectl /|.*\^kubectl\\ )')"
[ "$(wc -l <<<"$calls")" = 1 ] && [[ "$calls" == *'kubectl() { command kubectl --kubeconfig "$kubeconfig" --context "$context" "$@"; }'* ]] ||
  { echo "litmus_test: a kubectl command of litmus_run.sh names no context: $calls" >&2; exit 1; }
echo "litmus_test: ok"
