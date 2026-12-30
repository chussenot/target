#!/usr/bin/env bash
# The documentation gate (`mise run check-docs`): every Markdown file opens with
# a YAML front matter block that has non-empty `title` and `description` keys
# (docs/explanation/brief.md §14). An agent role under .claude/agents/ has `name` where others
# have `title`: Claude Code reads that key. Tool-owned Markdown is not checked: CHANGELOG.md,
# .github/, openspec/, .beads/, .agents/ and the skills under .claude/. Nor are the golden
# dossiers under fixtures/<name>/golden/: they are the bytes `target dossier --format md`
# prints, compared byte for byte by a test, and cannot carry a front matter.
set -euo pipefail
cd "$(dirname "$0")/.."

failures=0
fail() {
  printf 'check-docs: %s\n' "$*" >&2
  failures=$((failures + 1))
}

while IFS= read -r -d '' file; do
  [ -f "$file" ] || continue
  case "$file" in
    CHANGELOG.md | AGENTS.md | .github/* | openspec/* | .beads/* | .agents/* | .claude/skills/* | fixtures/*/golden/*) continue ;;
  esac
  if [ "$(head -n 1 -- "$file")" != "---" ]; then
    fail "$file: no front matter"
    continue
  fi
  # The block between the first two `---` lines.
  block="$(awk 'NR == 1 {next} /^---$/ {exit} {print}' "$file")"
  keys="title description"
  case "$file" in .claude/agents/*) keys="name description" ;; esac
  for key in $keys; do
    grep -qE "^$key: *[^ ]" <<<"$block" || fail "$file: front matter has no $key"
  done
done < <(git ls-files -z --cached --others --exclude-standard -- '*.md')

if [ "$failures" -gt 0 ]; then exit 1; fi
echo "check-docs: ok"
