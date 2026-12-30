#!/usr/bin/env bash
# Question 10, the independent readers: the hostile strings written by serde-saphyr, read by
# PyYAML (YAML 1.1 resolution) and by kubectl's Go YAML reader (sigs.k8s.io/yaml: YAML to
# JSON, then JSON to the object). `kubectl patch --local` contacts no cluster and prints the
# object as JSON: a value that Go resolved to a boolean or a number comes out as one, as the
# control at the end shows, and the comparison with cases.json then fails on it.
#   check-readers.sh <out-dir-of-yaml-emit>
set -euo pipefail
export PATH="$HOME/.local/bin:$HOME/.local/share/mise/shims:$PATH"
out="$1"
for variant in default noblock nofold quoteall forced yaml12; do
  file="$out/cases.$variant.yaml"
  python3 -I - "$file" "$out/cases.json" "$variant" <<'PY'
import json, sys, yaml
try:
    got = yaml.safe_load(open(sys.argv[1], encoding="utf-8"))["data"]
except yaml.YAMLError as error:
    print(f"{sys.argv[3]}: PyYAML {yaml.__version__}: REFUSED:", " ".join(str(error).split())[:160]); sys.exit(0)
want = json.load(open(sys.argv[2], encoding="utf-8"))
bad = [(k, want[i], v) for i, (k, v) in enumerate(sorted(got.items())) if v != want[i] or not isinstance(v, str)]
print(f"{sys.argv[3]}: PyYAML {yaml.__version__}: {len(want) - len(bad)}/{len(want)} read back as the same string", bad[:8])
PY
  if json="$(kubectl patch --local -f "$file" --type merge -p '{}' -o json 2>&1)"; then
    printf '%s' "$json" | python3 -I -c '
import json, sys
got = json.load(sys.stdin)["data"]; want = json.load(open(sys.argv[1], encoding="utf-8"))
bad = [(k, want[i], v) for i, (k, v) in enumerate(sorted(got.items())) if v != want[i]]
print(f"kubectl (Go): {len(want) - len(bad)}/{len(want)} decoded into map[string]string unchanged", bad[:8])' "$out/cases.json"
  else
    echo "kubectl (Go): REFUSED: $(printf '%s' "$json" | head -c 300)"
  fi | sed "s/^/$variant: /"
done
# The control: an unquoted boolean comes out as a JSON boolean, so the check above can fail.
printf 'apiVersion: v1\nkind: ConfigMap\nmetadata:\n  name: control\ndata:\n  k: true\n' > "$out/control.yaml"
printf 'control (k: true, unquoted): data = %s\n' \
  "$(kubectl patch --local -f "$out/control.yaml" --type merge -p '{}' -o json | jq -c .data)"
