#!/usr/bin/env bash
# usage: run.sh <scratch-dir> [extra app-config...]   (app installed in <scratch-dir>/app, Node 24 in <scratch-dir>/node24)
# Setup: @backstage/create-app@0.9.5 --skip-install; workspaces = packages/backend only; keep backend-defaults,
# plugin-catalog-backend(+module-logs), permission-backend/-common/-node, auth-backend + guest provider,
# better-sqlite3. app-config.examples.yaml also needs the example directory served on :7108.
# Probes: export SPIKE_CTL=<scratch-dir>/ctl, then python3 probe_*.py.
set -eu
S=$1; shift; HERE=$(cd "$(dirname "$0")" && pwd)
cp "$HERE"/backend/*.ts "$S"/app/packages/backend/src/
export PATH="$S/node24/node_modules/node-linux-x64/bin:$PATH" SPIKE_CTL="$S/ctl" EXAMPLES="${EXAMPLES:-$S/upstream/bs/packages/catalog-model/examples}"
mkdir -p "$SPIKE_CTL"
args=(--config "$HERE/app-config.yaml"); for c in "$@"; do args+=(--config "$HERE/$c"); done
cd "$S"/app/packages/backend
exec node ../../node_modules/@backstage/cli/bin/backstage-cli package start "${args[@]}"
