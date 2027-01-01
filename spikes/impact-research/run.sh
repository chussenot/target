#!/usr/bin/env bash
# Disposable. `run.sh chain` is the one command: from the fixture to roles -> readings -> exposure -> impact,
# and every raw output of the three studies. `run.sh check` does it again elsewhere and compares byte for byte.
set -euo pipefail
cd "$(dirname "$0")"
FIXTURE=../../fixtures/backstage/real-catalog
STUDIES=../../docs/explanation/studies
ONE=what-a-dependency-means TWO=what-an-outage-exposes THREE=products-and-capabilities

chain() {
  local out=$1 work roles=$STUDIES/$ONE/roles.tsv # the one file written by hand
  work=$(mktemp -d)
  mise x -- cargo build --release --locked --quiet
  mise x -- cargo build --release --locked --quiet -p target-cli --manifest-path ../../Cargo.toml
  local release
  release=$(mise x -- cargo metadata --format-version 1 --no-deps | jq -r .target_directory)/release
  local ir=$release/impact-research-spike target=$release/target
  mkdir -p "$out/$ONE" "$out/$TWO" "$out/$THREE"
  "$target" ingest --from-file "$FIXTURE" --data-dir "$work/data" >/dev/null 2>&1
  local data=$work/data readings=$out/$ONE/readings.tsv

  "$ir" inventory "$data" >"$out/$ONE/inventory.txt"
  "$ir" families "$data" "$roles" >"$work/families"
  python3 -I tables.py <"$work/families" >"$readings"
  "$ir" chain "$data" "$roles" "$readings" "$work" >"$out/$ONE/oracle.txt"
  mv "$work/exposure.tsv" "$out/$TWO/" && mv "$work/impact.tsv" "$out/$THREE/"

  m() { "$ir" measure "$data" "$roles" "$readings" "$1"; }
  m weights >"$out/$ONE/weights.txt"
  m direction >"$out/$ONE/direction.txt"
  m containment >"$out/$ONE/containment.txt"
  m apis >"$out/$ONE/apis.txt"
  m ranking >"$out/$TWO/ranking.txt"
  m shared >"$out/$TWO/shared.txt"
  m remedies >"$out/$TWO/remedies.txt"
  m products >"$out/$THREE/products.txt"
  uv run -q --no-project --with pyyaml python -I own_domain.py "$FIXTURE" >"$out/$THREE/own-domain.txt"

  m scenario >"$out/$THREE/scenario-resource-1250.txt"
  python3 -I levels.py "$out/$TWO/exposure.tsv" "$out/$THREE/impact.tsv" >"$out/$THREE/levels.txt"

  python3 -I tables.py --first <"$work/families" >"$work/first.tsv"
  {
    "$ir" measure "$data" "$roles" "$work/first.tsv" summary
    "$ir" measure "$data" "$roles" "$work/first.tsv" weights | grep -E 'build|can confirm'
  } >"$out/$ONE/before-correction.txt"
  {
    echo "## the table as committed" && m summary
    for v in guesses none; do
      echo "## roles: $v"
      python3 -I tables.py roles $v <"$roles" >"$work/roles-$v"
      "$ir" families "$data" "$work/roles-$v" | python3 -I tables.py >"$work/readings-$v"
      "$ir" measure "$data" "$work/roles-$v" "$work/readings-$v" summary
    done
    python3 -I tables.py roles three <"$roles" >"$work/roles-three"
    for a in carries does-not-carry; do
      echo "## roles: three, and every edge of an installation $a"
      "$ir" families "$data" "$work/roles-three" | python3 -I tables.py --installation=$a >"$work/readings-three"
      "$ir" measure "$data" "$work/roles-three" "$work/readings-three" summary
    done
  } >"$out/$ONE/roles-compared.txt"
  # What TARGET answers today for the scenario the gate tells.
  "$target" whatif --remove resource:default/resource-1250 --data-dir "$data" --format json |
    jq -S 'del(.snapshot)' >"$out/$THREE/whatif-resource-1250.json"
  rm -r "$work"
}

case ${1:-} in
  chain) chain "$STUDIES" ;;
  check)
    again=$(mktemp -d)
    chain "$again"
    for d in $ONE $TWO $THREE; do
      (cd "$again/$d" && find . -type f) | while read -r f; do cmp "$again/$d/$f" "$STUDIES/$d/$f"; done
    done
    rm -r "$again" && echo "the same bytes"
    ;;
  *) echo "run.sh chain|check" >&2 && exit 2 ;;
esac
