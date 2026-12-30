---
title: "ADR 0013: Store parsed operations, not API definitions"
description: "Decides brief §5."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0013: Store parsed operations, not API definitions

## Context

[API definition study](../studies/api-definition-parsing.md). The "original catalog entity" of §5
contains `spec.definition`, so §5 contradicts its own open question.

## Decision

Store SHA-256, size, format, parse status and operations. Remove `spec.definition` from the
stored entity. Parsers: serde_json (>= 1.0.157), serde-saphyr (pinned `=3.2.0`), protox-parse,
apollo-parser, with the limits of the study.

## Alternatives

| Option | Price |
|---|---|
| Drop (chosen) | A parser fix needs re-ingestion; old snapshots cannot be re-parsed |
| Keep raw | Megabytes per API; may contain internal hosts and example credentials |

## Consequences

serde-saphyr has a single maintainer: fixtures cover each status and hostile input, so a swap is
testable.
