---
title: "ADR 0008: Every signed-in user sees the whole graph"
description: "Records the known limitation of brief §4.3."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0008: Every signed-in user sees the whole graph

## Context

TARGET reads the catalog with a service token and serves it through the proxy. Catalog
permission policies are not applied to TARGET's output.

## Decision

Accept for the MVP, **only if** the operator confirms the catalog is readable by all engineers.

## Alternatives

| Option | Price |
|---|---|
| Accept and document (chosen) | Restricted entities, if any, are exposed to every signed-in user, service principals included |
| Ingest filter excluding restricted entities | Cheap, but the graph then has holes and blast radius understates |
| Backend plugin with permission checks | Correct; per-user graph filtering also changes every metric per user. Post-MVP |

## Consequences

Dossiers aggregate information that may be more sensitive than single entities (a list of the
most consequential things to break). Treat snapshot files and the API accordingly.
