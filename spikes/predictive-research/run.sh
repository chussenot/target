#!/usr/bin/env bash
# Disposable. `run.sh` writes the raw output of the study; `run.sh check` compares it byte for byte.
set -euo pipefail
cd "$(dirname "$0")"
OUT=../../docs/explanation/studies/where-it-can-break/measure.txt
work=$(mktemp -d)
mise x -- cargo build --release --locked --quiet -p target-cli --manifest-path ../../Cargo.toml
target=$(mise x -- cargo metadata --manifest-path ../../Cargo.toml --format-version 1 --no-deps | jq -r .target_directory)/release/target
"$target" ingest --from-file ../../fixtures/backstage/real-catalog --data-dir "$work/data" >/dev/null 2>&1
"$target" targets --data-dir "$work/data" --format json >"$work/targets.json"
python3 measure.py "$work"/data/snapshots/*.json "$work/targets.json" >"$work/measure.txt"
if [ "${1:-}" = check ]; then cmp "$work/measure.txt" "$OUT" && echo "the same bytes"; else mkdir -p "$(dirname "$OUT")" && cp "$work/measure.txt" "$OUT"; fi
rm -r "$work"
