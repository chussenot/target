---
title: Update the dependencies
description: Update a crate or an npm package with its lockfile, and run the gates each one needs.
audience: contributors
status: active
updated: 2026-12-30
---

# Update the dependencies

Nothing proposes these updates: Dependabot follows the GitHub Actions only. The tools of
`mise.toml` are another task, [Bump a pinned tool](bump-a-pinned-tool.md).

## A crate

1. See what could move:

   ```bash
   mise x -- cargo update --dry-run --verbose
   ```

   ```text
      Unchanged matchit v0.8.4 (available: v0.8.6)
       Updating reqwest v0.13.5 -> v0.13.6
   ```

2. Update one:

   ```bash
   mise x -- cargo update -p reqwest
   ```

   For a version outside the range of the root [`Cargo.toml`](../../Cargo.toml), or a crate
   pinned with `=`, edit the version there first. Read the comment above it: the exact pins have
   a reason.

3. Run the gates, which include `cargo deny`:

   ```bash
   mise run rust
   ```

   ```text
   advisories ok, bans ok, licenses ok, sources ok
   ```

4. Commit `Cargo.lock`, and `Cargo.toml` if it changed, as `build(deps): …`.

**After `utoipa`**, run `mise run openapi`: the committed document is its output. **After
`schemars`**, run `mise run schema`, for the same reason. **After
`rayon`, `petgraph` or anything that computes**, compare a
[benchmark](record-a-benchmark.md).

### When `cargo deny` refuses

`error[rejected]: failed to satisfy license requirements` names the licence, the crate and who
brings it in. Choose another crate, or add the licence to `allow` in
[`deny.toml`](../../deny.toml), as a decision of its own in the pull request. A list of
duplicate versions is a warning, and fails nothing.

### A new crate

Add it to `[workspace.dependencies]` in the root `Cargo.toml` with a comment saying what it is
for, then to the crate with `.workspace = true`. Give the reason in the body of the commit.
`target-core` takes nothing that does IO.

## An npm package

1. Update it in every member of the workspace that names it, keeping the exact pin:

   ```bash
   yarn up --exact @testing-library/jest-dom@8.0.0
   ```

2. Run the gates:

   ```bash
   mise run backstage
   ```

3. Commit the `package.json` files and `yarn.lock` together.

Leave the `@backstage/*` packages, React and its types to the release of Backstage. When you
update `@playwright/test`, install its browser and run
[the browser test](run-the-integration-tests.md#browser-test).

## Backstage

A new release of Backstage is not a routine update: no one has done one in this repository, and
`backstage-cli versions:bump` does not fit its layout. Run in `backstage/`, it stops because
`yarn.lock` is at the root. Run at the root, it writes a second `backstage.json` there and
turns the exact pins of the plugin into ranges.

[Add it to the plan](add-a-task-to-the-plan.md) as a task. The release is written in
`backstage/backstage.json` and in [Status](../reference/status.md), and `mise run lint-scripts`
compares the two.
