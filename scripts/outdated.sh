#!/usr/bin/env bash
# Print the pinned tools that have a newer release, one Markdown table row each,
# and nothing when all are current: `mise run outdated`, and
# .github/workflows/tools.yml, which keeps an issue open while there are any.
# Dependabot does not read mise.toml. Covers mise.toml, mise itself, the Rust
# toolchain, Backstage and the documentation theme.
set -euo pipefail
cd "$(dirname "$0")/.."

row() { # NAME PINNED LATEST
  [ -n "$3" ] || { echo "outdated: no latest version found for $1" >&2; exit 1; }
  [ "$2" = "$3" ] || printf '| %s | %s | %s |\n' "$1" "$2" "$3"
}
# The highest X.Y.Z tag of a repository, asked of git: no API, no token.
github_latest() { # REPOSITORY [TAG-PREFIX, default v]
  local tags prefix="${2-v}"
  tags="$(git ls-remote --tags --refs --sort=-v:refname "https://github.com/$1" "${prefix}[0-9]*")"
  grep -oE -m1 "refs/tags/${prefix}[0-9]+(\.[0-9]+)+\$" <<<"$tags" | grep -oE '[0-9]+(\.[0-9]+)+$'
}

mise outdated --bump --json | python3 -I -c '
import json, sys
for name, tool in sorted(json.load(sys.stdin).items()):
    if name == "kubectl":  # follows the Kubernetes of the node image of kind, not the latest
        continue
    print("|", name, "|", tool["current"], "|", tool["latest"], "|")'
row mise "$(grep -oE -m1 'min_version = "[^"]+' mise.toml | cut -d'"' -f2)" "$(github_latest jdx/mise)"
row Rust "$(grep -oE -m1 'channel = "[^"]+' rust-toolchain.toml | cut -d'"' -f2)" "$(github_latest rust-lang/rust "")"
if [ -f backstage/backstage.json ]; then
  row Backstage "$(grep -oE '[0-9]+(\.[0-9]+)+' backstage/backstage.json)" "$(github_latest backstage/backstage)"
fi
# The documentation theme, pinned in the [env] table of mise.toml: PyPI says what is latest.
row mkdocs-material "$(grep -oE -m1 '"mkdocs-material==[0-9.]+' mise.toml | cut -d= -f3)" \
  "$(curl -fsS https://pypi.org/pypi/mkdocs-material/json | python3 -I -c 'import json, sys; print(json.load(sys.stdin)["info"]["version"])')"
