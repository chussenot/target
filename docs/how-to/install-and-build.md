---
title: Install and build
description: Build the target binary from this repository and put it on your path.
audience: users, contributors
status: active
updated: 2026-12-30
---

# Install and build

There is no release and no published binary: `target` is built from this repository.

To work on the code rather than use the tool, follow
[Set up a development environment](set-up-a-development-environment.md) instead.

## Before you start

You need a clone of the repository, [mise](https://mise.jdx.dev) activated in your shell, and
[rustup](https://rustup.rs) with a C compiler. mise installs the pinned tools; rustup installs
the pinned Rust toolchain on first use.

## Steps

From the root of the repository:

1. Install the tools:

   ```sh
   mise trust
   mise install
   ```

2. Build the binary and install it. The first build takes some minutes:

   ```sh
   mise run install
   ```

   It copies `target` into Cargo's bin directory, `~/.cargo/bin`, which rustup puts on your
   path. Run it again after a `git pull` to replace the installed copy.

To build without installing, run `cargo build --release -p target-cli` and put the build
directory on the path of this shell. Through mise that directory is outside the repository,
which is why the path is asked of `cargo metadata`:

```sh
export PATH="$(cargo metadata --format-version 1 | jq -r .target_directory)/release:$PATH"
```

## Check it worked

```sh
target --version
```

```text
target 0.2.0
```

## Next

- New to TARGET: [Your first analysis](../tutorials/01-your-first-analysis.md), on a small catalog
  from this repository.
- With a catalog of your own: [Take the data gate](take-the-data-gate.md).
- [Install shell completion](install-shell-completion.md).

Every command and option: [Command line](../reference/cli.md). Why it is one binary:
[ADR 0002](../explanation/decisions/0002-one-binary-pure-core.md).
