---
title: TARGET status
description: Where the work stands. Updated at the end of every session.
status: active
updated: 2026-12-29
---

# Status

**Stage:** E, implementation. Slice 3, the HTTP API, is done; Slice 4, the Backstage plugin, is
next (`tgt-4.1`). Gates 1 and 2 are passed: see [reviews/gate-1.md](reviews/gate-1.md) and
[reviews/gate-2.md](reviews/gate-2.md). Work queue: `bd ready`.

| Stage | State |
|---|---|
| 0 Bootstrap | done |
| A Research | done: seven spikes, seven studies in `studies/` |
| B Architecture | approved: [architecture.md](architecture.md), 16 ADRs, [risks.md](risks.md) |
| Gate 1 | approved 2026-12-29 |
| C OpenSpec, D Beads | done: 8 specs, 40 tasks, 45 beads |
| Gate 2 | passed by instruction, review findings resolved |
| E Implementation | Slice 1 done except the data gate (`tgt-1.12`, the operator's): `ingest`, `coverage`. Slice 2 done: `targets`, `whatif`, `diff`, `dossier`, the generated catalog and `mise run bench`; every command is in the [demo](demo.md). Slice 3 done: `target serve`, every endpoint of brief §9 and the OpenAPI document, each with its curl command in the demo. Slice 4 next |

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
- Not held yet, of spec `http-api`, "Single read-only container": the scenario "Nothing written
  outside the data directory", and the container itself in "Empty volume, then restart", which
  is held on a plain process. Both need the image of `tgt-5.3`.

Still open before the MVP: the data gate (`tgt-1.12`); Slice 4, the Backstage plugin; Slice 5,
verification. The scenarios of spec `topology-visualization` that name `generated-large` belong
to Slice 4.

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
