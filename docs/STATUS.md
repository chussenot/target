---
title: TARGET status
description: Where the work stands. Updated at the end of every session.
status: active
updated: 2026-12-30
---

# Status

**Stage:** E, implementation. Slice 4, the Backstage plugin, is done; Slice 5, verification, is
next (`tgt-5.1`). Gates 1 and 2 are passed: see [reviews/gate-1.md](reviews/gate-1.md) and
[reviews/gate-2.md](reviews/gate-2.md). Work queue: `bd ready`.

| Stage | State |
|---|---|
| 0 Bootstrap | done |
| A Research | done: seven spikes, seven studies in `studies/` |
| B Architecture | approved: [architecture.md](architecture.md), 16 ADRs, [risks.md](risks.md) |
| Gate 1 | approved 2026-12-29 |
| C OpenSpec, D Beads | done: 8 specs, 40 tasks, 45 beads |
| Gate 2 | passed by instruction, review findings resolved |
| E Implementation | Slice 1 done except the data gate (`tgt-1.12`, the operator's): `ingest`, `coverage`. Slice 2 done: `targets`, `whatif`, `diff`, `dossier`, the generated catalog and `mise run bench`; every command is in the [demo](demo.md). Slice 3 done: `target serve`, every endpoint of brief §9 and the OpenAPI document, each with its curl command in the demo. Slice 4 done: the plugin, its two views, and `mise run e2e`, the plugin in a browser through the proxy; where to click is in the demo. Slice 5 next |

Gate 1 packet merged to `main` on 2026-12-29 (pull request 1). The operator allowed pushing.

## Slice 2, as it stands

- The analysis of one snapshot: projections D and U, every metric of brief §6, the labels with
  their evidence, what-if removal, snapshot diff and the dossier, each in `table`, `json` and
  `md`, byte-identical on any number of threads.
- Held by the ten shape fixtures and their oracle, by golden dossiers, and by the invariants of
  brief §11 on `generated-large` (10,000 entities, 40,000 declared relations, seeded:
  [fixtures/README.md](../fixtures/README.md)).
- `mise run bench` on a loaded 4-core machine: ingest 1.2 s, every analysis command between 0.4
  and 0.8 s, peak memory 276 MB (404 MB for `diff`, which holds two snapshots). Loading and
  checking the snapshot is about 0.4 s of each command; the whole analysis is 0.16 s on one
  thread, betweenness 0.05 s of it. The baseline is recorded by `tgt-5.2`.

## Slice 3, as it stands

- `target serve`: one read-only process, `GET` only, a bearer token from `TARGET_API_TOKEN` and
  loopback only without one, problem documents (RFC 9457) for every refusal, one JSON log
  record per request and per refresh. It reads the catalog again on an interval and keeps the
  previous snapshot when a refresh fails or collapses.
- The endpoints under `/api/v1`: `snapshots`, `snapshots/diff`, `coverage`, `targets` (sorted,
  filtered, paged by a cursor bound to its snapshot), `dossier` (JSON or Markdown),
  `graph/neighborhood` (at most 500 elements), `graph/path`, `graph/overview`, `whatif` and
  `openapi.json`. A JSON body is the document the matching command prints.
- The contract: [openapi/target.openapi.json](../openapi/target.openapi.json) is generated from
  the handlers and from the response types, served at `/api/v1/openapi.json` and committed.
  `mise run check` fails when the two differ, when a route is served and not described or the
  reverse, or when a real response of a fixture does not validate against its schema;
  `mise run openapi` writes the copy. Slice 4 generates the plugin's types from that file.
- Of spec `http-api`, "Single read-only container": both scenarios are held on the image, in
  the kind cluster, by `mise run smoke` ([harness.md](harness.md), "Deployment smoke test"),
  which is not part of `check` and not in CI. "Empty volume, then restart" is also held on a
  plain process by `mise run check`.

## Slice 4, as it stands

- `plugins/backstage-plugin-target`, a frontend plugin on the new frontend system of Backstage
  1.58.0, installed in the test application of `backstage/`. One navigation entry, TARGET, and
  two views. It calls the API through the Backstage proxy only, with `GET`, and never holds the
  TARGET token; its types are generated from the committed OpenAPI document.
- Targets: the table the API ranks, sorted, filtered by facets and paged by the API, never in
  the browser; the dossier of the selected target with its Markdown form; a what-if from it, up
  to 50 removals.
- Topology Explorer: the neighbourhood the API returns for one entity, on a Cytoscape canvas and
  as text, with expansion, truncation said, direction and class filters, path highlighting and
  grouping by declared system and domain; without an entity, a search field and the overview.
- Both views state the snapshot and the excluded types, stay on one snapshot, and say in text
  when the service is unavailable, refuses the credentials or no longer holds the snapshot.
- Held by component tests on recorded answers of `target serve` (`mise run plugin`, in `check`)
  and by `mise run e2e`: Chromium, the proxy and `target serve`, all real, 13 tests in about
  40 s, in CI after the live test ([harness.md](harness.md), "End-to-end browser test").
- The API gained, for the plugin: `listLimit` on the dossier, the facets and the bounded groups
  of a targets page ([architecture.md](architecture.md), section 7).
- Not held in a browser: a refresh while a view is open (the service loses a snapshot in the
  test by being started on another data directory), and what the harness lists as left to the
  component tests.

Still open before the MVP: the data gate (`tgt-1.12`); Slice 5, verification.

## Toolchain (checked 2026-12-29)

| Tool | Version |
|---|---|
| rustc / cargo | 1.100.1 (pinned) |
| Node | 26.15.1 (pinned in mise; Backstage 1.58 needs ^24.15 or ^26.13) |
| Backstage (pinned for spikes) | 1.58.0 |
| petgraph / rustworkx-core | 0.8.3 / 0.18.1 |
| Cocogitto | 7.0.0 |
| Go (spike comparison only) | 1.27.5 |
| OpenSpec | 2.5.0 (`openspec init --tools claude`; single `spec-driven` schema) |
| Beads | 1.4.2 (embedded Dolt; `bd init` writes `AGENTS.md` and agent integrations and commits) |
| mise | 2026.12.10 or newer; tools install from `mise.lock` |
| kind / kubectl | 0.33.0 / 1.37.4 |

OpenSpec and Beads were initialized in a scratch directory only. The repository gets
them in Stages C and D.

The harness (pinned tools, CI, session hook, kind, Backstage test application) was adapted
from a2p on 2026-12-29: [harness.md](harness.md).
