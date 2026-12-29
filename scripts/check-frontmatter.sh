#!/usr/bin/env bash
# Every Markdown file carries YAML front matter (docs/BRIEF.md §14).
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
status=0
while IFS= read -r -d '' file; do
  [ -f "$file" ] || continue
  if [ "$(head -n 1 -- "$file")" != "---" ]; then
    echo "missing front matter: $file" >&2
    status=1
  fi
done < <(git ls-files -z --cached --others --exclude-standard -- '*.md')
exit "$status"
