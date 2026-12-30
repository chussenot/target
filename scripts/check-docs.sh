#!/usr/bin/env bash
# The documentation gate (`mise run check-docs`; CI's ci and docs workflows). It fails
# on what MkDocs' strict build does not catch:
#
#   1. Front matter. Every Markdown file opens with a front matter block that is valid YAML
#      and whose `title` and `description` are non-empty strings (brief §14). Every page under
#      docs/, and README.md, also has an `audience`. An agent role under .claude/agents/ has
#      `name` where others have `title`: Claude Code reads that key. The YAML is read by
#      scripts/front_matter.py, with the parser MkDocs itself uses: uv runs it in the
#      environment of the pinned theme, which asks PyPI for it the first time.
#   2. Diátaxis. Every page under docs/ sits in one of the four sections (tutorials/,
#      how-to/, reference/, explanation/) or is the home page, docs/index.md, and every
#      section opens with an index.md.
#   3. Navigation. mkdocs.yml's `nav` lists every page under docs/ exactly once, and names
#      no page that does not exist. MkDocs reports an unlisted page only at INFO, so
#      without this check a new page silently misses the site.
#
# Dead links and stale anchors are the strict build's job (`mise run docs-build`).
# Tool-owned Markdown is not checked: CHANGELOG.md, .github/, openspec/, .beads/, .agents/
# and the skills under .claude/. Nor are the golden files under fixtures/<set>/<name>/golden/, the
# dossiers of `backstage` and the packages of `proposals`: they are the bytes `target` writes,
# compared byte for byte by a test, and cannot carry a front matter.
set -euo pipefail
cd "$(dirname "$0")/.."

failures=0
fail() {
  printf 'check-docs: %s\n' "$*" >&2
  failures=$((failures + 1))
}

: "${MKDOCS_MATERIAL:?is set by mise.toml: run this through \`mise run check-docs\`}"

SECTIONS="tutorials how-to reference explanation"

# 1. Front matter, of every Markdown file that git tracks or would track.
to_parse=""
while IFS= read -r -d '' file; do
  [ -f "$file" ] || continue
  case "$file" in
    CHANGELOG.md | AGENTS.md | .github/* | openspec/* | .beads/* | .agents/* | .claude/skills/* | fixtures/*/*/golden/*) continue ;;
  esac
  if [ "$(head -n 1 -- "$file")" != "---" ]; then
    fail "$file: no front matter (the first line must be ---)"
    continue
  fi
  if [ "$(awk 'NR > 1 && /^---$/ { found = 1; exit } END { print found + 0 }' "$file")" != 1 ]; then
    fail "$file: front matter is not closed by a --- line"
    continue
  fi
  keys="title description"
  case "$file" in
    .claude/agents/*) keys="name description" ;;
    README.md | docs/*) keys="title description audience" ;;
  esac
  to_parse+="$file"$'\t'"$keys"$'\n'
done < <(git ls-files -z --cached --others --exclude-standard -- '*.md')
problems="$(printf '%s' "$to_parse" \
  | uv run --quiet --no-project --with "$MKDOCS_MATERIAL" python -I scripts/front_matter.py)"
while IFS= read -r problem; do
  [ -z "$problem" ] || fail "$problem"
done <<<"$problems"

# Byte order from here on: sort and comm must agree, and in a UTF-8 locale uutils' do not.
export LC_ALL=C

# The pages of the site: what is on disk, as MkDocs sees it. site/ is outside docs/.
pages="$(find docs -type f -name '*.md' | sort)"

# 2. Diátaxis sections.
for file in $pages; do
  [ "$file" = docs/index.md ] && continue
  section="${file#docs/}"
  section="${section%%/*}"
  case " $SECTIONS " in
    *" $section "*) ;;
    *) fail "$file: outside the four Diátaxis sections ($SECTIONS); move it into the one whose question it answers" ;;
  esac
done
[ -f docs/index.md ] || fail "docs/index.md is missing: the home page"
for section in $SECTIONS; do
  [ -f "docs/$section/index.md" ] || fail "docs/$section/index.md is missing: each section opens with an index page"
done

# 3. nav <-> files, both ways. The nav block runs from `nav:` to the next
#    top-level key; every *.md path in it is a page.
nav="$(awk '/^nav:/ { inside = 1; next } inside && /^[^[:space:]#]/ { exit } inside' mkdocs.yml \
  | grep -oE '[A-Za-z0-9_./-]+\.md' | sed 's#^#docs/#' | sort)"
missing_from_nav="$(comm -23 <(printf '%s\n' "$pages") <(printf '%s\n' "$nav"))"
missing_on_disk="$(comm -13 <(printf '%s\n' "$pages") <(printf '%s\n' "$nav" | uniq))"
duplicated_in_nav="$(printf '%s\n' "$nav" | uniq -d)"
for file in $missing_from_nav; do fail "$file is not in mkdocs.yml nav"; done
for file in $missing_on_disk; do fail "mkdocs.yml nav names $file, which does not exist"; done
for file in $duplicated_in_nav; do fail "mkdocs.yml nav lists $file more than once"; done

if [ "$failures" -gt 0 ]; then
  printf 'check-docs: %d problem(s)\n' "$failures" >&2
  exit 1
fi
printf 'check-docs: %d pages, front matter, sections and nav all consistent\n' "$(printf '%s\n' "$pages" | wc -l)"
