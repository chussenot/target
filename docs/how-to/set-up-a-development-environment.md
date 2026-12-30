---
title: Set up a development environment
description: Clone the repository, install the pinned tools, run the first check, and build the work queue.
audience: contributors
status: active
updated: 2026-12-30
---

# Set up a development environment

From a clone to a passing `mise run check`.

## Before you start

- [mise](https://mise.jdx.dev/getting-started.html), at least the `min_version` of
  [`mise.toml`](../../mise.toml), and [rustup](https://rustup.rs).
- `git`, `curl` and `python3` from the system.
- About 12 GB of disk. After a first check, the Cargo build directory holds 5.6 GB and
  `node_modules` 1.1 GB; the tools and the toolchain come on top.
- Docker, only for the [smoke test](run-the-integration-tests.md#smoke-test).

## Steps

1. Clone, trust the configuration and install the tools:

   ```bash
   git clone https://github.com/chussenot/target
   cd target
   mise trust
   mise install
   ```

   The last line reads `mise all tools are installed`.

2. Run every gate:

   ```bash
   mise run check
   ```

   The first run downloads the Rust toolchain, the crates and the npm packages, then compiles
   everything. With the downloads already cached, it took 5 minutes on 4 cores; the next run,
   2 minutes. A gate that fails: [Run the checks](run-the-checks.md).

3. Build the work queue from the committed export, and install its git hooks:

   ```bash
   chmod 700 .beads
   bd bootstrap
   bd hooks install --beads
   ```

   `bd bootstrap` ends with `Imported … issues from …/.beads/issues.jsonl`. Never run
   `bd init`: it starts an empty database and writes instruction files for other tools.

4. Check the queue answers:

   ```bash
   bd ready
   ```

## Where the build goes

Through mise, Cargo builds in `~/.cache/target-tool/cargo`, shared by every worktree, and no
`target/` directory appears. Plain `cargo` in a shell where mise is not
[activated](https://mise.jdx.dev/getting-started.html) does not see that setting: it builds
everything again in `target/`. Activate mise, or prefix the command:

```bash
mise x -- cargo test -p target-core
```

## In a Claude Code cloud session

Steps 1 and 3 are done before your first command by
[the session hook](../reference/harness.md#cloud-sessions). Run step 2.

If a tool is not found, put mise's directories on the path:

```bash
export PATH="$HOME/.local/bin:$HOME/.local/share/mise/shims:$PATH"
```

If a download is refused, the hook's report at the start of the session names the blocked
hosts: add them to the allowed domains of the environment.

## Next

[Work a bead](work-a-bead.md), then
[commit and open a pull request](commit-and-open-a-pull-request.md).
