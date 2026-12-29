---
title: TARGET agent instructions
description: Entry point for coding agents working in this repository.
status: active
updated: 2026-12-29
---

# TARGET

Source of intent: [docs/BRIEF.md](docs/BRIEF.md). Read it and [docs/STATUS.md](docs/STATUS.md)
at the start of every session. When evidence contradicts the brief, follow §12.4.

## Invariants (brief §3)

- Edge `u → v` means **u requires v**. Failure travels against the arrow. The blast
  radius of `v` is every node that can reach `v`.
- Backstage relation pairs collapse into one canonical edge. `providesApi` is reversed:
  the API requires its provider.
- `partOf` and `ownedBy` are attributes. They never create a path in any analysis.
- `library` components are excluded from the dependency projection by default, and
  every output states what was excluded.
- Declared dependencies are conjunctive. Never say "redundant", "alternative path" or
  "fallback". Say "Potential SPOF", "upper bound" next to every blast radius, and
  "declared" for anything read from the catalog.
- Two projections, never mixed: D (directed, impact) and U (undirected, connectivity only).
- Operations inherit their API's position. Do not rank them.
- Same snapshot and tool version give byte-identical output.

## Commands

| Command | Does |
|---|---|
| `mise run check` | front matter, format, clippy with `-D warnings`, tests |
| `mise run fixtures` | arrives with Slice 1 |
| `mise run bench` | arrives with Slice 2 |
| `mise run demo` | arrives with Slice 5 |

## Rules

- Conventional commits, small. Do not push unless the operator says so. Never commit a secret.
- `target/` is Cargo's build directory: ignore it only as `/target/`.
- Spike code in `spikes/` is disposable and never becomes production code.
- Recurring subagent roles live in `.claude/agents/`.
