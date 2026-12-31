#!/usr/bin/env bash
# The pinned Litmus on a kind cluster of its own, for tests only. Nothing of it is part of the
# product: TARGET installs, applies and starts nothing (ADR 0017).
#
#   scripts/litmus.sh up           create the cluster `target-litmus` when there is none, or start
#                                  it again if it is stopped, then `install`
#   scripts/litmus.sh install      install Litmus 3.33.0 and the fixture workload on that cluster
#   scripts/litmus.sh fault        print the pod-delete fault file as the harness applies it
#   scripts/litmus.sh dry-run      submit the manifests of every golden package as a server-side dry
#                                  run: nothing is stored and no experiment exists afterwards
#   scripts/litmus.sh kubeconfig   check the cluster and print the path of its kubeconfig
#   scripts/litmus.sh down         delete the cluster and its kubeconfig
#
# The kubeconfig of this cluster is a file of the harness, never ~/.kube/config: the current
# context of the machine is neither read nor changed, and every kubectl command names both the
# file and the context `kind-target-litmus`. Every command but `up` refuses to run when that
# cluster does not exist, and all of them refuse a cluster of that name the harness did not
# create. A script that works on the cluster starts with
# `kubeconfig="$(scripts/litmus.sh kubeconfig)"`.
#
# The node of a cloud session has no network, so the images are pulled on the host, checked
# against their digests and copied into the node, and `imagePullPolicy: Always` becomes
# `IfNotPresent` in the copy of the two Litmus files that is applied. The files of
# crates/target-litmus/vendor stay as published.
#
# Needs: docker with its daemon running, kind, kubectl, jq, flock. Not part of `mise run check`.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd -P)"
vendor="$(dirname "$here")/crates/target-litmus/vendor/3.33.0"
cluster="target-litmus"
context="kind-$cluster"
state="${XDG_CACHE_HOME:-$HOME/.cache}/target-tool/litmus"
kubeconfig="$state/kubeconfig"
timeout="${LITMUS_TIMEOUT:-180}" # seconds, for each wait

# The images the manifests name, with the digest of their index. The registry the manifests name
# for Litmus is a redirect to Docker Hub: the image is pulled there and tagged with that name.
litmus_registry="litmuschaos.docker.scarf.sh"
litmus_images=(
  "litmuschaos/chaos-operator:3.33.0@sha256:e65d0dd6af5ecd7796a0ecd51e62dcc3034f5bfc048800e41f6ed27421c18767"
  "litmuschaos/chaos-runner:3.33.0@sha256:58d6a64021e22423944f11866cf824cb6e0985ac096de4c227848d5fed81dafd"
  "litmuschaos/go-runner:3.33.0@sha256:45175ec4e505677b629f51d2f06f930018b9a9882db0732b7b362c4db2bfde1a"
)
workload_image="registry.k8s.io/e2e-test-images/agnhost:2.47@sha256:cc249acbd34692826b2b335335615e060fdb3c0bca4954507aa3a1d1194de253"

k() { kubectl --kubeconfig "$kubeconfig" --context "$context" "$@"; }

refuse() {
  echo "litmus: $1" >&2
  echo "litmus: nothing was sent to any cluster; the context needed is $context" >&2
  exit 1
}

exists() { grep -qx "$cluster" <<<"$(kind get clusters 2>/dev/null)"; }

# The address and the certificate authority a kubeconfig on standard input gives for its cluster.
identity() { grep -E '^ *(server|certificate-authority-data):' | sed 's/^ *//' | LC_ALL=C sort; }

# The id of the container that is the node of the cluster. It is recorded when the cluster is
# created, and another cluster of the same name has another.
node_id() { docker container inspect "$cluster-control-plane" --format '{{.Id}}' 2>/dev/null; }

# Refuses unless the cluster exists and is the one this harness created, running or stopped.
created() {
  exists || refuse "the kind cluster $cluster does not exist: mise run litmus -- up"
  [ -f "$kubeconfig" ] && [ -f "$state/node" ] && [ "$(node_id)" = "$(cat "$state/node")" ] ||
    refuse "a kind cluster $cluster exists and this harness did not create it"
}

# The same, and it runs, and the kubeconfig of the harness leads to it.
guard() {
  local live
  created
  live="$(kind get kubeconfig --name "$cluster" 2>/dev/null)" || refuse "the kind cluster $cluster does not run: mise run litmus -- up"
  [ "$(identity <<<"$live")" = "$(identity <"$kubeconfig")" ] || refuse "$kubeconfig does not lead to the kind cluster $cluster"
}

# The file $1 with its one pull policy changed, on standard output.
patched() {
  [ "$(grep -c 'imagePullPolicy: Always' "$1")" = 1 ] || { echo "litmus: $1 does not hold one pull policy" >&2; return 1; }
  sed 's/imagePullPolicy: Always/imagePullPolicy: IfNotPresent/' "$1"
}

# pulled NAME:TAG@DIGEST: the image is on the host under NAME:TAG, and is the one of the digest.
pulled() {
  local name="${1%@*}" digest="${1#*@}" digests
  docker image inspect "$name" >/dev/null 2>&1 || docker pull --quiet "$name" >/dev/null
  digests="$(docker image inspect "$name" --format '{{range .RepoDigests}}{{println .}}{{end}}')"
  grep -qF "@$digest" <<<"$digests" ||
    { echo "litmus: $name is not $digest" >&2; exit 1; }
}

install() {
  local image name names=() rules answer
  for image in "${litmus_images[@]}"; do
    pulled "$image"
    name="${image%@*}"
    docker tag "$name" "$litmus_registry/$name"
    names+=("$litmus_registry/$name")
  done
  pulled "$workload_image"
  names+=("${workload_image%@*}")
  KUBECONFIG="$kubeconfig" KIND_CLUSTER="$cluster" "$here/kind.sh" load "${names[@]}"

  patched "$vendor/litmus-operator-v3.33.0.yaml" | k apply --server-side -f - >/dev/null
  k wait --for=condition=Established --timeout="${timeout}s" \
    crd/chaosengines.litmuschaos.io crd/chaosexperiments.litmuschaos.io crd/chaosresults.litmuschaos.io >/dev/null
  k --namespace litmus rollout status deployment/chaos-operator-ce --timeout="${timeout}s" >/dev/null
  echo "ok   the CRDs are established and the operator runs"

  k apply -f "$here/litmus/workload.yaml" -f "$here/litmus/service-account.yaml" >/dev/null
  patched "$vendor/pod-delete-fault.yaml" | k --namespace shop apply -f - >/dev/null
  rules="$(k --namespace shop get role litmus-runner --output json | jq -cS .rules)"
  [ "$rules" = "$(k --namespace shop get chaosexperiment pod-delete --output json | jq -cS .spec.definition.permissions)" ] ||
    { echo "litmus: the Role litmus-runner does not hold the rules the fault publishes" >&2; exit 1; }
  echo "ok   the service account litmus-runner has the $(jq length <<<"$rules") rules the fault publishes"

  k --namespace shop rollout status deployment/hub-selector --timeout="${timeout}s" >/dev/null
  answer="$(k --namespace shop exec deployment/hub-selector -- curl --silent --max-time 5 --retry 10 --retry-delay 1 --retry-all-errors \
    --output /dev/null --write-out '%{http_code}' http://hub-selector.shop.svc.cluster.local:8080/health)"
  [ "$answer" = 200 ] || { echo "litmus: the workload answers $answer from inside the cluster" >&2; exit 1; }
  echo "ok   two replicas of hub-selector answer 200 from inside the cluster"
  echo "litmus: Litmus 3.33.0 on the kind cluster $cluster, context $context of $kubeconfig"
}

# Submits every manifest of every golden package, and says which one the cluster refuses.
dry_run() {
  local package file packages=0 failed=0
  for package in "$(dirname "$here")"/fixtures/proposals/*/golden; do
    [ -d "$package" ] || continue
    packages=$((packages + 1))
    for file in chaosexperiment-pod-delete.yaml chaosengine.yaml; do
      if k --namespace shop apply --dry-run=server --validate=strict -f "$package/manifests/$file" >/dev/null; then
        echo "ok   $(basename "$(dirname "$package")")/$file"
      else
        echo "FAIL $(basename "$(dirname "$package")")/$file" >&2
        failed=1
      fi
    done
  done
  [ "$packages" -gt 0 ] || { echo "litmus: no golden package under fixtures/proposals" >&2; exit 1; }
  [ "$failed" = 0 ] || { echo "litmus: the cluster refuses a golden package" >&2; exit 1; }
  echo "litmus: the cluster of $context accepts the $packages golden packages; a dry run stores nothing"
}

case "${1:-}" in
  up)
    if exists; then
      created
      KUBECONFIG="$kubeconfig" KIND_CLUSTER="$cluster" "$here/kind.sh" up
    else
      mkdir -p "$state"
      # One creation at a time: the cluster of another run of this script is never taken for this one's.
      exec 9>"$state/lock"
      flock -n 9 && ! exists || refuse "another run of this harness is creating $cluster"
      rm -f "$kubeconfig" "$state/node"
      # Until its node is recorded, `down` refuses this cluster: a creation that fails or is interrupted removes it here.
      trap 'KUBECONFIG="$kubeconfig" "$here/kind.sh" down' EXIT
      trap 'exit 130' INT
      trap 'exit 143' TERM
      export KIND_CLUSTER="$cluster"
      KUBECONFIG="$kubeconfig" "$here/kind.sh" up 9>&-
      node_id >"$state/node"
      trap - EXIT INT TERM
      exec 9>&-
    fi
    guard
    install
    ;;
  install)
    guard
    install
    ;;
  fault)
    patched "$vendor/pod-delete-fault.yaml"
    ;;
  dry-run)
    guard
    dry_run
    ;;
  kubeconfig)
    guard
    echo "$kubeconfig"
    ;;
  down)
    created
    KUBECONFIG="$kubeconfig" KIND_CLUSTER="$cluster" "$here/kind.sh" down
    rm -f "$kubeconfig" "$kubeconfig.lock" "$state/node"
    for image in "${litmus_images[@]}"; do
      docker image rm "$litmus_registry/${image%@*}" >/dev/null 2>&1 || true
    done
    ;;
  *)
    sed -n '2,20p' "$0" | sed 's/^# \{0,1\}//'
    exit 2
    ;;
esac
