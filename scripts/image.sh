#!/usr/bin/env bash
# Builds a container image from the Dockerfile of this repository.
#
#   scripts/image.sh                          the image of `target`, as target:<version of the workspace>
#   scripts/image.sh target NAME:TAG          the same, under another name
#   scripts/image.sh mock-catalog NAME:TAG    test only: the stand-in catalog of scripts/smoke.sh
#
# The binary is built inside the build, by the pinned Rust image, not on this machine: the
# image depends on the Dockerfile and on the sources and on nothing installed here.
#
# Behind a proxy (HTTPS_PROXY set), cargo inside the build needs it too: the proxy and NO_PROXY
# are passed as build arguments, which Docker keeps out of the image and of its history; the
# network of the host when the proxy listens on loopback, which a build container cannot
# reach otherwise; and the CA bundle named by IMAGE_CA_BUNDLE (default: CARGO_HTTP_CAINFO),
# as a build secret, when the proxy re-signs TLS.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd -P)"
repo="$(dirname "$here")"

stage="${1:-target}"
case "$stage" in
  target | mock-catalog) ;;
  *)
    sed -n '2,7p' "$0" | sed 's/^# \{0,1\}//' >&2
    exit 2
    ;;
esac
version="$(grep -m1 -oE '^version = "[^"]+"' "$repo/Cargo.toml" | cut -d'"' -f2)"
image="${2:-target:$version}"

arguments=(--target "$stage" --tag "$image" --provenance=false)
proxy="${HTTPS_PROXY:-${https_proxy:-}}"
if [[ -n "$proxy" ]]; then
  arguments+=(--build-arg "HTTPS_PROXY=$proxy" --build-arg "NO_PROXY=${NO_PROXY:-${no_proxy:-}}")
  if [[ "$proxy" =~ ^[a-z]+://(127\.[0-9.]+|localhost|\[::1\])(:|/|$) ]]; then
    arguments+=(--network host)
  fi
fi
ca="${IMAGE_CA_BUNDLE:-${CARGO_HTTP_CAINFO:-}}"
if [[ -n "$ca" ]]; then
  [[ -r "$ca" ]] || { echo "image: cannot read the CA bundle $ca" >&2; exit 1; }
  arguments+=(--secret "id=ca,src=$ca")
fi

docker build "${arguments[@]}" "$repo"
