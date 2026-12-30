---
title: Bump a pinned tool
description: "Change the version of a pinned tool: the pin, the lockfile, the copies that must agree, one commit."
audience: contributors, maintainers
status: active
updated: 2026-12-30
---

# Bump a pinned tool

Tools are pinned, never `latest`. `mise run outdated` lists the pins that have a newer
release; the workflow `tools.yml` keeps one issue open with the same list.

## A tool of `mise.toml`

1. Edit the pin in [`mise.toml`](../../mise.toml).
2. Write the lockfile again:

   ```bash
   MISE_LOCKED=0 mise lock
   ```

3. Run `mise install`, then `mise run check`.
4. Commit `mise.toml` and `mise.lock` together.

Forgetting step 2 fails `mise install`: `locked = true` makes mise install from `mise.lock`
and nothing else.

## A pin written in several files

`scripts/pins_test.sh`, part of `mise run lint-scripts`, fails when the copies disagree.

| Pin | Written in |
|---|---|
| mise itself | `min_version` in `mise.toml`, the session hook, every workflow |
| The Rust toolchain | `rust-toolchain.toml`, [Status](../reference/status.md), the build image of the `Dockerfile` |
| Backstage | `backstage/backstage.json`, [Status](../reference/status.md) |

## The documentation theme

`mkdocs-material` is pinned in `MKDOCS_MATERIAL`, in the `[env]` table of `mise.toml`, and
nowhere else: the workflow reads it through `mise run docs-build`. Edit it, run
`mise run docs-build`, commit. `mise.lock` does not hold it.

What each tool is for: [Development harness](../reference/harness.md#tools).
