---
title: Install and build
description: Install the pinned tools, run the gates, build the target binary, and print a first dossier from a fixture.
audience: users, contributors
status: active
updated: 2026-12-30
---

# Install and build

There is no release and no published binary: `target` is built from this repository.

## Before you start

You need [mise](https://mise.jdx.dev) and rustup. Every other tool is pinned in
[`mise.toml`](../../mise.toml) and installed from [`mise.lock`](../../mise.lock); the Rust
toolchain is pinned in [`rust-toolchain.toml`](../../rust-toolchain.toml) and installed by
rustup on first use.

## 1. Install the tools and run the gates

```sh
mise install                  # the pinned tools
mise run check                # the whole local CI: docs, scripts, specs, Rust, plugin, test application
```

What each gate does: [Development harness](../reference/harness.md#tasks).

## 2. Build the binary and put it on the path

```sh
cargo build --release -p target-cli
export PATH="$(cargo metadata --format-version 1 | jq -r .target_directory)/release:$PATH"
```

Through mise the build directory is outside the repository, which is why the path is asked of
`cargo metadata`.

## 3. Ingest a fixture and read a dossier

```sh
export TARGET_DATA_DIR="$(mktemp -d)"
target ingest --from-file fixtures/shared-database
target targets
target dossier resource:default/db --format md
```

Every command and option: [Command line](../reference/cli.md). How to read the words of the
output: [How to read what TARGET says](../explanation/reading-the-output.md).

## 4. See the whole product

```sh
mise run demo -- --no-serve   # the acceptance points of brief §15 on fixtures, a few seconds after the build
mise run demo                 # the same, then the service and the plugin in Backstage until Ctrl-C
```

`mise run demo` needs no credential and no catalog: it reads the fixtures of this repository,
from their files and, page by page, from a mock catalog it starts and stops. With the service
it starts `target serve` and the Backstage test application, checks the proxy between them
and prints the address of the two views, <http://localhost:7007/target>; it needs
`mise run check` or `mise run backstage` done once, for the Node dependencies. It draws no
view itself: `mise run e2e` drives the two views in Chromium. What each of its eleven lines
shows, and every command by hand, slice by slice: [Run the demo](run-the-demo.md).

## Next

On your own catalog, the first step is [the data gate](take-the-data-gate.md).
