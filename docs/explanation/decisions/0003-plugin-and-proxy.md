---
title: "ADR 0003: Frontend plugin through the proxy backend"
description: "Confirms brief §4.3."
audience: contributors
status: approved
updated: 2026-12-31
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

## Amendment (Gate 4, 2026-12-31)

A backend plugin now stands beside the proxy, for agents only
([ADR 0029](0029-agent-backend-plugin.md)): actions can only be registered by one. It takes the
second alternative above for the tools, and leaves the frontend on the proxy. The price named
above for the proxy stands: it checks no permission. So the permission of the new plugin closes
the tools and not the graph ([ADR 0032](0032-agent-authorization.md)).
