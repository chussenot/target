#!/usr/bin/env bash
# The refusals of scripts/litmus.sh, without Docker and without a cluster: kind, docker and
# kubectl are stand-ins that record how they are called. Spec litmus-export, "Harness acts on its
# own kind cluster only", scenario "Another context is current": a command fails before sending
# any request and names the context it would have needed.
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
echo "litmus_test: ok"
