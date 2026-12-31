#!/usr/bin/env bash
# Self-test of scripts/count-workload-hints.py: a snapshot whose entities carry no annotation at
# all is refused, because its zeros say nothing of a catalog. No `target`, no network.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

fail() {
  echo "count_workload_hints_test: $*" >&2
  exit 1
}

# One component. $1: its `metadata` as JSON.
snapshot() {
  printf '{"id":"0123456789abcdef","content":{"edges":[]},"raw":{"component:default/a":{"kind":"Component","metadata":%s}}}\n' "$1"
}

labels=""
for label in cluster-coupling cycle-member fan-in-hub fan-out-hub potential-spof shared-api shared-resource transit-point; do
  labels+="${labels:+,}{\"id\":\"$label\",\"targets\":0,\"edges\":0}"
done
printf '{"toolVersion":"0","snapshot":{"id":"0123456789abcdef","toolVersion":"0"},"analysis":{},"data":{"targets":[{"ref":"component:default/a","kind":"component","labels":[]}],"labelCounts":[%s],"matched":1,"total":1}}\n' \
  "$labels" >"$work/targets.json"

count() {
  python3 -I "$here/count-workload-hints.py" --snapshot "$work/snapshot.json" --targets-json "$work/targets.json"
}

for metadata in '{"name":"a"}' '{"name":"a","annotations":{}}'; do
  snapshot "$metadata" >"$work/snapshot.json"
  if count >"$work/out" 2>"$work/err"; then
    fail "a snapshot without any annotation was counted: $metadata"
  fi
  [[ ! -s "$work/out" ]] || fail "counts were printed beside the refusal"
  grep -q "no entity of snapshot 0123456789ab carries any annotation" "$work/err" ||
    fail "the refusal does not say why: $(cat "$work/err")"
done

# An annotation that is no hint: zero hints is then a result, and is printed.
snapshot '{"name":"a","annotations":{"backstage.io/managed-by-location":"url:x"}}' >"$work/snapshot.json"
count >"$work/out" || fail "a snapshot with annotations and no hint was refused"
grep -q '"anyHint": 0' "$work/out" || fail "zero hints were not counted"

echo "count_workload_hints_test: ok"
