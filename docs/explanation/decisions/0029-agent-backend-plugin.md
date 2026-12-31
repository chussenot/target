---
title: "ADR 0029: A backend plugin for agents, beside the proxy"
description: "Amends ADR 0003: a Backstage backend plugin appears, for agents only."
audience: contributors
status: approved
updated: 2026-12-31
---

# ADR 0029: A backend plugin for agents, beside the proxy

## Context

[ADR 0003](0003-plugin-and-proxy.md) refused a backend plugin for the MVP. Actions can only be registered by
one ([the study](../studies/actions-registry-and-mcp.md), question 1).

## Decision

Add `plugins/backstage-plugin-target-backend`, plugin id `target`. It registers actions and has no route of its
own. The frontend plugin keeps the proxy. The plugin reads `target.baseUrl` and `target.token` from the
Backstage configuration; a schema marks the token secret, so it never reaches the browser.

ADR 0003 carries the amendment of [Gate 4](../reviews/gate-4.md), which links here.

## Alternatives

| Option | Price |
|---|---|
| A backend plugin beside the proxy (chosen) | A second package to release with Backstage; the address of the service in two places |
| Move the frontend to the backend plugin too | One place, and permissions for the interface; rewrites a tested path for no question of the change brief |
| No plugin, MCP in the Rust service | Bypasses the identity of Backstage |

## Consequences

- The address and the token are configured twice: for the proxy and for the plugin. The documentation says so.
- The registry exposes the actions over HTTP under `/api/target/.backstage/actions/v1`, with the same checks.
