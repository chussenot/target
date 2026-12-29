---
title: TARGET status
description: Where the work stands. Updated at the end of every session.
status: active
updated: 2026-12-29
---

# Status

**Stage:** 0 done, A in progress. **Next gate:** Gate 1.

| Stage | State |
|---|---|
| 0 Bootstrap | done |
| A Research | in progress |
| B Architecture | not started |
| Gate 1 | not reached |

## Toolchain (checked 2026-12-29)

| Tool | Version |
|---|---|
| rustc / cargo | 1.100.1 (pinned) |
| Node | 24 (pinned in mise; Backstage 1.58 refuses 22) |
| Cocogitto | 7.0.0 |
| Go (spike comparison only) | 1.27.5 |
| OpenSpec | 2.5.0 (`openspec init --tools claude`; single `spec-driven` schema) |
| Beads | 1.4.2 (embedded Dolt; `bd init` writes `AGENTS.md` and agent integrations and commits) |
| mise | 2026.12.20 |

OpenSpec and Beads were initialized in a scratch directory only. The repository gets
them in Stages C and D.
