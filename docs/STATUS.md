---
title: TARGET status
description: Where the work stands. Updated at the end of every session.
status: active
updated: 2026-12-29
---

# Status

**Stage:** E, implementation. Slice 2 is done; Slice 3, the HTTP API, is next (`tgt-3.1`,
`target serve`). Gates 1 and 2 are passed: see [reviews/gate-1.md](reviews/gate-1.md) and
[reviews/gate-2.md](reviews/gate-2.md). Work queue: `bd ready`.

| Stage | State |
|---|---|
| 0 Bootstrap | done |
| A Research | done: seven spikes, seven studies in `studies/` |
| B Architecture | approved: [architecture.md](architecture.md), 16 ADRs, [risks.md](risks.md) |
| Gate 1 | approved 2026-12-29 |
| C OpenSpec, D Beads | done: 8 specs, 40 tasks, 45 beads |
| Gate 2 | passed by instruction, review findings resolved |
| E Implementation | Slice 1 done except the data gate (`tgt-1.12`, the operator's): `ingest`, `coverage`. Slice 2 done: `targets`, `whatif`, `diff`, `dossier`, the generated catalog and `mise run bench`; every command is in the [demo](demo.md). Slice 3 next |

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

Still open before the MVP: the data gate (`tgt-1.12`); Slice 3, the HTTP API; Slice 4, the
Backstage plugin; Slice 5, verification. The scenarios of specs `http-api` and
`topology-visualization` that name `generated-large` belong to Slices 3 and 4.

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
