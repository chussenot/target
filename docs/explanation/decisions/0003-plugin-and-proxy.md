---
title: "ADR 0003: Frontend plugin through the proxy backend"
description: "Confirms brief §4.3."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0003: Frontend plugin through the proxy backend

## Context

Proved end to end on Backstage 1.58.0: [plugin study](../studies/backstage-plugin.md).

## Decision

Confirm §4.3; the proxy snippet is correct as written. Refused methods return **404, not 405**.

## Alternatives

| Option | Price |
|---|---|
| Proxy (chosen) | No per-user permissions (ADR 0008) |
| Backstage backend plugin | A second backend artifact to release with Backstage; enables permission checks. Post-MVP |
| Browser calls `target serve` directly | Own authentication, CORS and ingress to build and secure |

## Consequences

`serve` must answer its own health probes: the proxy refuses HEAD. With no `TARGET_API_TOKEN`,
`serve` starts only when bound to localhost.
