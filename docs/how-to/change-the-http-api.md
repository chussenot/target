---
title: Change the HTTP API
description: Change a handler or a response type, then regenerate the contract, the types of the plugin and the recorded answers.
audience: contributors
status: active
updated: 2026-12-31
---

# Change the HTTP API

The handlers are the source. The OpenAPI document, the types of the plugin and the recorded
answers are made from them, in that order.

## Before you start

`mise run check` passed once, for the Node dependencies. The change is specified: the baseline
is [`http-api`](../../openspec/specs/http-api/spec.md), which you do not edit, and what
changes goes in the delta of the active change,
[`openspec/changes/experiment-proposals/specs/http-api/spec.md`](../../openspec/changes/experiment-proposals/specs/http-api/spec.md),
as an added requirement, or as a modified one with its whole new text.

## Steps

1. Change the code:

   | To change | Edit |
   |---|---|
   | a field of a response | the type in `crates/target-core/src/dto/`; its doc comment becomes the description |
   | a field of a proposal | the type in `crates/target-proposal/src/contract.rs`, then `mise run schema`: the document takes the definitions of that schema |
   | a parameter or a route | the handler in `crates/target-cli/src/serve/routes/`, with its `#[utoipa::path]` |
   | a new route, also | `paths(...)` in `crates/target-cli/src/serve/openapi.rs`, and a request in `sample` of `crates/target-cli/tests/serve_openapi.rs` |

2. Write the document, and read its diff: it is what clients will see.

   ```bash
   mise run openapi
   git diff openapi/
   ```

3. Run the contract tests:

   ```bash
   mise x -- cargo test --locked -p target-cli --test serve_openapi
   ```

4. Write the types of both plugins:

   ```bash
   mise run plugin-types
   ```

5. If the content of an answer changed, record the answers the component tests replay:

   ```bash
   mise x -- scripts/record_plugin_responses.sh
   ```

   It takes about 15 seconds once built, and uses `127.0.0.1:8791` (`RECORD_PORT` changes it).
   Every recording changes, because each holds the time of its ingest. Put back the files where
   nothing else changed:

   ```bash
   recorded=plugins/backstage-plugin-target/src/__testUtils__/recorded
   git diff --name-only -- "$recorded" | while read -r file; do
     [ -n "$(git diff -I'IngestedAt|lastSeenAt|First ingested' -- "$file")" ] || git restore -- "$file"
   done
   git diff "$recorded"
   ```

   For a new route or a new case, add a `record` line to the script first.

6. Use the change in the plugins, then run their gates:

   ```bash
   mise run plugin
   mise run plugin-backend
   ```

7. Update [HTTP API](../reference/http-api.md), then run `mise run check`, and
   [the browser test](run-the-integration-tests.md#browser-test) if a view changed.

8. Commit the document with the handler, and the types with it or just after.

## What goes wrong

- **`the OpenAPI document the handlers generate is not the committed copy`**: step 2. The test
  prints the first line that differs.
- **`(served and not documented, documented and not served)`**: the two lists name the route
  that is missing on one side.
- **`no sample request for the route …`**: add one to `sample`, as in step 1.
- **`Generated types are not up-to-date!`**: step 4.
- **The component tests pass on old answers.** Nothing compares the recordings with the
  service: only step 5 brings them up to date.

The rules every route follows, and why: [Architecture](../explanation/architecture.md#7-api-contract)
§7.
