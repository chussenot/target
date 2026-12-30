---
title: "ADR 0002: One binary, IO-free core"
description: "Confirms brief §4.2."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0002: One binary, IO-free core

## Decision

Confirm §4.2. Workspace of two crates: `target-core` (model, normalization, analytics, dossier;
no IO, no async, no clock) and `target-cli` (binary `target`: catalog client, snapshot store,
CLI, HTTP server).

## Alternatives

| Option | Price |
|---|---|
| Two crates (chosen) | IO modules of `ingest` and `serve` share a crate; boundaries inside it are by module only |
| Separate `target-catalog` and `target-server` crates | Cleaner compile boundaries, more public API to maintain. Split when a second data source exists, not before (§2) |
| Single crate | No compiler enforcement that the core stays IO-free |

## Consequences

Time and tool version are passed into the core as values, which keeps output deterministic.
