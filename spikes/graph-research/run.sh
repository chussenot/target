#!/usr/bin/env bash
# Disposable: every command behind the raw outputs of the studies of docs/explanation/brief-graph-research.md.
# A record of what was typed, in order; run a block, not the file. Nothing else may load the machine meanwhile.
# The raw outputs are beside their study, scratch paths shortened to $S.
set -euo pipefail
S=${S:?a scratch directory}
B=${B:?the release directory of cargo}
cd "$(dirname "$0")"
FIXTURE=../../fixtures/backstage/real-catalog

build() {
  mkdir -p "$S/bin"
  mise x -- cargo build --release --locked
  cp "$B/gr" "$S/bin/gr-glibc" && cp "$B/target-alloc" "$S/bin/target-glibc"
  mise x -- cargo build --release --locked --features mimalloc --target-dir "$S/mi-glibc"
  cp "$S/mi-glibc/release/gr" "$S/bin/gr-glibc-mi" && cp "$S/mi-glibc/release/target-alloc" "$S/bin/target-glibc-mi"
  RUSTFLAGS="-C target-feature=+crt-static" mise x -- cargo build --release --locked \
    --target x86_64-unknown-linux-gnu --target-dir "$S/static-glibc" --bin target-alloc
  cp "$S/static-glibc/x86_64-unknown-linux-gnu/release/target-alloc" "$S/bin/target-glibc-static"
  # musl, in the builder of the image; behind a proxy, give it the proxy and the certificates.
  docker run --rm --network host -v "$PWD/../..:/src:ro" -v "$S/musl:/out" -e RUSTUP_TOOLCHAIN=1.100.1 \
    -w /src/spikes/graph-research --entrypoint sh rust:1.100.1-alpine -c '
    cargo build --release --locked --target-dir /out/sys &&
    cargo build --release --locked --features mimalloc --target-dir /out/mi'
  cp "$S/musl/sys/release/gr" "$S/bin/gr-musl" && cp "$S/musl/sys/release/target-alloc" "$S/bin/target-musl"
  cp "$S/musl/mi/release/gr" "$S/bin/gr-musl-mi" && cp "$S/musl/mi/release/target-alloc" "$S/bin/target-musl-mi"
  # target:0.3.1 is the image built from this tree; target-image is its binary, copied out with `docker cp`.
  # The image of the same-limits runs is target:0.3.1 with its binary replaced by the static glibc one.
  mkdir -p "$S/glimg" && cp "$S/bin/target-glibc-static" "$S/glimg/target"
  printf 'FROM target:0.3.1\nCOPY target /usr/local/bin/target\n' >"$S/glimg/Dockerfile"
  docker build -t gr-target:glibc-static "$S/glimg"
}

catalogs() {
  uv run -q --no-project --with pyyaml python -I grow.py $FIXTURE "$S/cat/real-50k" 50000
  uv run -q --no-project --with pyyaml python -I grow.py $FIXTURE "$S/cat/real-50k-200k" 50000 200000
  "$B/generated-large" "$S/cat/large-10k"
  "$B/generated-large" --dense "$S/cat/dense-10k"
  "$B/generated-large" --entities 50000 --relations 200000 "$S/cat/large-50k"
  "$B/generated-large" --dense --entities 50000 --relations 200000 "$S/cat/dense-50k"
  "$B/gr" spike-yaml "$S/cat/study-10k"
  cp -R "$FIXTURE" "$S/cat/real"
  for c in real real-50k real-50k-200k large-10k dense-10k large-50k dense-50k study-10k; do
    "$B/target" ingest --from-file "$S/cat/$c" --data-dir "$S/$c"
    uv run -q --no-project --with pyyaml python -I yaml2json.py "$S/cat/$c" "$S/json/$c.json"
  done
}

performance_at_scale() {
  (cd ../.. && mise run bench -- --whatif-requests 200) >"$S/bench-10k.txt"
  "$B/gr" facts "$S/real" >"$S/facts.txt"
  for c in real large-10k dense-10k real-50k real-50k-200k large-50k; do echo "## $c"; "$B/gr" phases "$S/$c" 3 4; done >"$S/phases.txt"
  { echo "## dense-50k"; "$B/gr" phases "$S/dense-50k" 1 4; } >"$S/phases-dense.txt"
  for c in real-50k real-50k-200k large-50k; do python3 -I commands.py "$S/bin/target-glibc" "$S/$c" "$S/cat/$c" 3; done >"$S/commands-50k.txt"
  {
    python3 -I commands.py "$S/target-image" "$S/large-50k" "$S/cat/large-50k" 2
    python3 -I commands.py "$S/bin/target-glibc-static" "$S/large-10k" "$S/cat/large-10k" 5 ingest,coverage,targets,whatif
  } >"$S/commands-image.txt"
  for c in real-50k real-50k-200k large-50k; do python3 -I more.py diff "$S/bin/target-glibc" "$S/$c"; done >"$S/diff-50k.txt"
  for c in real-50k-200k large-50k; do echo "## $c musl"; "$S/bin/gr-musl" phases "$S/$c" 3 2; done >"$S/phases-musl-50k.txt"
  {
    for c in real large-10k; do
      python3 -I service.py latency "$S/bin/target-glibc" "$S/$c" 4 200 200
      python3 -I service.py latency "$S/target-image" "$S/$c" 2 200 200
    done
    for c in real-50k real-50k-200k large-50k; do python3 -I service.py latency "$S/bin/target-glibc" "$S/$c" 4 200 60; done
    python3 -I service.py latency "$S/target-image" "$S/large-50k" 2 100 40
  } >"$S/latency.txt"
  {
    for c in real large-10k; do for m in idle busy; do
      python3 -I service.py refresh "$S/bin/target-glibc" "$S/json/$c.json" 2 0 $m 10
      python3 -I service.py refresh image:target:0.3.1 "$S/json/$c.json" 2 1024 $m 10
    done; done
    for c in real-50k large-50k; do
      for m in idle busy; do python3 -I service.py refresh image:target:0.3.1 "$S/json/$c.json" 2 0 $m 6; done
      python3 -I service.py refresh "$S/bin/target-glibc" "$S/json/$c.json" 2 0 busy 6
    done
    python3 -I service.py refresh image:target:0.3.1 "$S/json/large-50k.json" 2 1024 idle 6
  } >"$S/refresh.txt"
  r() { python3 -I service.py refresh "$@"; }
  {
    for c in real large-10k; do
      r image:target:0.3.1 "$S/json/$c.json" 2 1024 busy 10
      r image:gr-target:glibc-static "$S/json/$c.json" 2 1024 busy 10
      GR_ENV=MALLOC_ARENA_MAX=2 r image:gr-target:glibc-static "$S/json/$c.json" 2 1024 busy 10
    done
    r image:target:0.3.1 "$S/json/real-50k-200k.json" 2 3072 busy 3
    r image:target:0.3.1 "$S/json/large-50k.json" 2 3072 busy 4
    r image:gr-target:glibc-static "$S/json/large-50k.json" 2 3072 busy 4
    GR_ENV=MALLOC_ARENA_MAX=2 r image:gr-target:glibc-static "$S/json/large-50k.json" 2 3072 busy 4
  } >"$S/refresh-same-limits.txt"
}

unexplained_costs() {
  {
    "$B/gr" brandes "$S/dense-10k" 2
    "$B/gr" brandes "$S/study-10k" 2
    "$B/gr" brandes study 2
  } >"$S/r31.txt"
  "$B/gr" variants "$S/dense-10k" >"$S/r31-variants.txt"
  for c in large-10k real; do for v in glibc musl glibc-mi musl-mi; do echo "## $c $v"; "$S/bin/gr-$v" phases "$S/$c" 5 4; done; done >"$S/r26-phases.txt"
  for v in target-image bin/target-glibc bin/target-musl bin/target-glibc-mi bin/target-musl-mi; do
    python3 -I commands.py "$S/$v" "$S/large-10k" "$S/cat/large-10k" 5 ingest,coverage,targets,whatif
  done >"$S/r26-commands.txt"
  for v in glibc musl glibc-mi musl-mi; do
    perf record -e cpu-clock -F 1999 -g -o "$S/perf/$v.data" "$S/bin/target-$v" targets --threads 1 --data-dir "$S/large-10k" --format json >/dev/null
    perf report -i "$S/perf/$v.data" --no-children --stdio --percent-limit 1 -g none
  done >"$S/r26-perf.txt"
  # static-glibc-dns.txt: `target ingest --catalog-url http://NAME` in an image FROM scratch, on a docker network
  # where one NAME answers 404 and the other does not exist.
}

labels_and_experiments() {
  for c in real large-10k; do "$B/stability" "$S/$c" 50 >"$S/stability-$c.txt"; done
  "$B/evolve" "$S/real" >"$S/evolve.txt"
  python3 -I drafts.py "$S/bin/target-glibc" "$S/real" >"$S/drafts.txt"
  python3 -I more.py edges "$S/real" >"$S/edges.txt"
  python3 -I more.py first "$S/bin/target-glibc" "$S/real" >"$S/first-listed.txt"
}

"$@"
