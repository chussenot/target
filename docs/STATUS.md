---
title: TARGET status
description: Where the work stands. Updated at the end of every session.
status: active
updated: 2026-12-29
---

# Status

**Stage:** E, implementation, Slice 1. Gates 1 and 2 are passed: see
[reviews/gate-1.md](reviews/gate-1.md) and [reviews/gate-2.md](reviews/gate-2.md). Work queue: `bd ready`.

| Stage | State |
|---|---|
| 0 Bootstrap | done |
| A Research | done: seven spikes, seven studies in `studies/` |
| B Architecture | approved: [architecture.md](architecture.md), 16 ADRs, [risks.md](risks.md) |
| Gate 1 | approved 2026-12-29 |
| C OpenSpec, D Beads | done: 8 specs, 40 tasks, 45 beads |
| Gate 2 | passed by instruction, review findings resolved |
| E Implementation | Slice 1 done except the data gate (`tgt-1.12`, the operator's): `ingest`, `coverage`, [demo](demo.md). Slice 2 next |

Gate 1 packet merged to `main` on 2026-12-29 (pull request 1). The operator allowed pushing.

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
