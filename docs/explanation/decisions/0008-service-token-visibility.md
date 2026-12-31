---
title: "ADR 0008: Every signed-in user sees the whole graph"
description: "Records the known limitation of brief §4.3."
audience: contributors
status: approved
updated: 2026-12-31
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

## Amendment (Gate 4, 2026-12-31)

The limit holds for the tools for agents ([ADR 0032](0032-agent-authorization.md)): every caller
allowed to use them reads the whole graph, and the stored proposals with their namespaces,
selectors, in-cluster addresses and service account names. One thing is new with an agent: an
answer goes to the model it uses, which can be outside the organisation. An instance that does
not want agents to read stored proposals leaves the three actions out with
`backend.actions.filter.exclude`.
