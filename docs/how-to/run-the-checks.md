---
title: Run the checks
description: Run the gates before a commit, find which one failed, run it alone, and fix the usual failures.
audience: contributors
status: active
updated: 2026-12-31
---

# Run the checks

```bash
mise run check
```

It runs six gates in order and stops at the first that fails. It takes about 2 minutes once
everything is built.

## Find the gate that failed

Read the end of the output upwards: the first `ERROR task failed` names the gate, and its
message is just above. Here the gate is `check-docs`:

```text
[check-docs] $ scripts/check-docs.sh
check-docs: docs/how-to/x.md: no front matter (the first line must be ---)
check-docs: docs/how-to/x.md is not in mkdocs.yml nav
check-docs: 2 problem(s)
[check-docs] ERROR task failed
```

## Run it alone, and fix it

| Gate | Usual failure | Fix |
|---|---|---|
| `mise run commits-check` | `Errored commit: …` | [Rewrite the message](commit-and-open-a-pull-request.md#when-a-message-is-refused) |
| `mise run check-docs` | no front matter, or a page not in `nav` | [Write documentation](write-documentation.md) |
| `mise run lint-scripts` | a shellcheck code such as `SC2164`; or a line that starts with `pins_test:` | Fix the script; or [make the copies of the pin agree](bump-a-pinned-tool.md#a-pin-written-in-several-files) |
| `mise run openspec-check` | `must include at least one scenario` | Fix the spec it names, under `openspec/` |
| `mise run rust` | see below | |
| `mise run backstage` | see below | |

Run the whole of `mise run check` again before you commit: the gates after the one that failed
did not run.

### `rust`

Four commands, in this order: format, clippy, tests, `cargo deny`.

- **`Diff in …`**: the format. Run `mise x -- cargo fmt --all`.
- **A clippy error**: every warning is an error. `unwrap()` and `dbg!` are refused.
- **A test failed**: run its file alone. The last line of the output gives the arguments:

  ```bash
  mise x -- cargo test --locked -p target-core --test label_fixtures
  ```

- **`the OpenAPI document … is not the committed copy`**: [Change the HTTP API](change-the-http-api.md).
- **`these dossiers differ from their golden files`**: [write the golden files again](add-a-fixture.md#golden-dossiers)
  if the change of the dossier is meant.
- **`error[rejected]` or an advisory from `cargo deny`**: [Update the dependencies](update-the-dependencies.md#when-cargo-deny-refuses).

### `backstage`

It installs the Yarn workspace, runs `mise run plugin` and `mise run plugin-backend`, then checks and
builds the test application. After one full run, one plugin alone is quicker:

```bash
mise run plugin
mise run plugin-backend
yarn workspace @internal/backstage-plugin-target test ExplorerView   # the tests of one view
```

- **`The lockfile would have been modified by this install`**: a `package.json` changed without
  `yarn.lock`. Run `yarn install` and commit both.
- **`Generated types are not up-to-date!`**: run `mise run plugin-types`.

## When it passes and CI fails

CI runs more than `check`. Run what it adds:

```bash
mise run fixtures               # the oracle of the analysis expectations
mise run demo -- --no-serve     # the acceptance points on fixtures
mise run docs-build             # dead links and stale anchors
```

and the [live test and the browser test](run-the-integration-tests.md).

If `commits-check` says `skipped, this clone has no origin/main`, it checked nothing: run
`git fetch origin main`.

What each task does: [Development harness](../reference/harness.md#tasks).
