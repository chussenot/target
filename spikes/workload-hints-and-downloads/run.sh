#!/usr/bin/env bash
# Spike, disposable. Shows where a snapshot keeps Kubernetes annotations and how `raw` ages.
# Usage: run.sh <target-binary> <scratch-dir>
set -euo pipefail
target=$1
scratch=$2
here=$(cd "$(dirname "$0")" && pwd)
data="$scratch/data"
rm -rf "$data"
mkdir -p "$data"

ingest() { "$target" ingest --from-file "$here/$1" --data-dir "$data" | sed -n 's/^snapshot //p' | head -1; }
ns() { jq -r '.raw["component:default/checkout"].metadata.annotations["backstage.io/kubernetes-namespace"]' "$data/snapshots/$1.json"; }

id1=$(ingest entities-v1.yaml)
file="$data/snapshots/$id1.json"
echo "v1 id            $id1"
echo "members          $(jq -c 'keys' "$file")"
echo "raw keys         $(jq -c '.raw | keys' "$file")"
echo "raw annotations  $(jq -c '.raw["component:default/checkout"].metadata.annotations' "$file")"
echo "raw selector     $(jq -c '.raw["component:default/basket"].metadata.annotations["backstage.io/kubernetes-label-selector"]' "$file")"
echo "content node     $(jq -c '.content.nodes[] | select(.id=="component:default/checkout")' "$file")"
echo "'kubernetes' in content: $(jq -c '.content' "$file" | grep -c kubernetes || true)"
before=$(sha256sum "$file" | cut -d' ' -f1)

id2=$(ingest entities-v2.yaml)
echo "v2 id            $id2 (annotations and etag changed in the catalog)"
echo "same id          $([ "$id1" = "$id2" ] && echo yes || echo no)"
echo "file unchanged   $([ "$before" = "$(sha256sum "$file" | cut -d' ' -f1)" ] && echo yes || echo no)"
echo "stored namespace $(ns "$id2")   catalog says shop-v2"

id3=$(ingest entities-v3.yaml)
echo "v3 id            $id3 (one title added: content changed)"
echo "stored namespace $(ns "$id3")"
echo "snapshots        $(find "$data/snapshots" -type f | wc -l)"
