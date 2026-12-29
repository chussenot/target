---
title: TARGET status
description: Where the work stands. Updated at the end of every session.
status: active
updated: 2026-12-29
---

# Status

**Stage:** 0, A and B done. **Stopped at Gate 1**, waiting for the operator: see
[reviews/gate-1.md](reviews/gate-1.md).

| Stage | State |
|---|---|
| 0 Bootstrap | done |
| A Research | done: seven spikes, seven studies in `studies/` |
| B Architecture | proposed: [architecture.md](architecture.md), 16 ADRs, [risks.md](risks.md) |
| Gate 1 | **open** |
| C OpenSpec, D Beads | not started |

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
