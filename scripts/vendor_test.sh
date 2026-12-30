#!/usr/bin/env bash
# The files of Litmus carried in crates/target-litmus/vendor/3.33.0 are the published ones, byte
# for byte: recomputes the SHA-256 of each and compares it with SHA256SUMS, which the README of
# the directory and ADR 0022 must repeat. Scenarios of spec litmus-export: "Vendored bytes
# changed" and "Vendored CRDs changed". Then checks itself: one byte changed in a temporary copy
# of each file must fail and name the file and the two hashes.
set -euo pipefail
cd "$(dirname "$0")/.."

vendor=crates/target-litmus/vendor/3.33.0
adr=docs/explanation/decisions/0022-operator-mode-litmus-3-33.md
files=(litmus-operator-v3.33.0.yaml pod-delete-fault.yaml)

# recorded FILE: the hash SHA256SUMS records for it.
recorded() { awk -v file="$1" '$2 == file { print $1 }' "$vendor/SHA256SUMS"; }

# verify DIR FILE: FILE in DIR has the recorded hash.
verify() {
  local want got
  want="$(recorded "$2")"
  [ -f "$1/$2" ] || { echo "vendor_test: $1/$2 is missing" >&2; return 1; }
  got="$(sha256sum <"$1/$2" | cut -d' ' -f1)"
  [ "$got" = "$want" ] || { echo "vendor_test: $1/$2 has SHA-256 $got, SHA256SUMS records $want" >&2; return 1; }
}

listed="$(awk '{ print $2 }' "$vendor/SHA256SUMS" | LC_ALL=C sort | tr '\n' ' ')"
[ "$listed" = "${files[*]} " ] || { echo "vendor_test: SHA256SUMS lists '$listed', not '${files[*]} '" >&2; exit 1; }
for file in "${files[@]}"; do
  hash="$(recorded "$file")"
  for text in "$vendor/README.md" "$adr"; do
    grep -qF "$hash" "$text" || { echo "vendor_test: $text does not name $hash, the SHA-256 of $file" >&2; exit 1; }
  done
  verify "$vendor" "$file"
done

copy="$(mktemp -d)"
trap 'rm -rf "$copy"' EXIT
for file in "${files[@]}"; do
  # The first character of the file becomes an X: same length, one byte changed.
  { printf X; tail -c +2 "$vendor/$file"; } >"$copy/$file"
  if message="$(verify "$copy" "$file" 2>&1)"; then
    echo "vendor_test: one byte of $file changed and the test passed" >&2
    exit 1
  fi
  for part in "$file" "$(recorded "$file")" "$(sha256sum <"$copy/$file" | cut -d' ' -f1)"; do
    [[ "$message" == *"$part"* ]] || { echo "vendor_test: the failure on $file does not name $part: $message" >&2; exit 1; }
  done
done
echo "vendor_test: ok, ${#files[@]} files of Litmus 3.33.0 as published"
