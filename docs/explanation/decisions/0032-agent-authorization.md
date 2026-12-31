---
title: "ADR 0032: One read permission for users, a plugin restriction for static tokens, and no filtering"
description: "Refines change brief §5.4 with what the pinned version does; keeps the limit of ADR 0008."
audience: contributors
status: proposed
updated: 2026-12-31
---

# ADR 0032: One read permission for users, a plugin restriction for static tokens, and no filtering

## Context

Measured ([the study](../studies/actions-registry-and-mcp.md), questions 3 and 4): the permission framework is asked about users and never about services.
Over MCP a static token arrives as `plugin:mcp-actions`, its subject lost, and a token restricted by permission name
gets no tool at all.

## Decision

- One permission, `target.analysis.read`, action `read`.
- Every action is registered through one function. It sets the permission as `visibilityPermission`, and
  checks it again before calling the service. The second check costs one call and holds if the alpha registry
  stops enforcing the first.
- A user without the permission sees no tool, and a call answers "not found".
- **A static token is granted by its restriction to the plugin `target`, and by nothing else.** The
  documentation gives one form: restricted to `mcp-actions` and `target`, without a permission name.
- For production the documentation recommends the sign-in of a user, and presents a static token as a grant of
  the whole graph to whoever holds it.
- No filtering by entity: every caller allowed reads the whole graph ([ADR 0008](0008-service-token-visibility.md)).

## Alternatives

| Option | Price |
|---|---|
| Policy for users, restriction for tokens (chosen) | A policy that denies does not stop a static token |
| Refuse service principals | Every caller is a named user; no agent without a browser sign-in, and the test application cannot run the tools with a static token |
| Filter by the catalog permissions of the caller | Changes what every count means; outside this change |

## Consequences

- With `permission.enabled: false` every authenticated user may read. The how-to says so.
- The plugin cannot log which agent called with a static token. The audit events of the MCP Actions backend
  hold the subject and the tool. The plugin logs the principal it sees, the action, the snapshot and the duration.
- **Installing the plugin opens the whole graph to every existing static token without restrictions**, and to other backend
  plugins (reasoned from "services are never asked", not run). The how-to asks the operator to read `backend.auth.externalAccess` first.
- A call the registry refuses, for the permission or a parameter, never reaches the plugin: only the audit of the MCP
  backend records it, and a refused call made directly to the registry endpoint is not in that audit.
- The proxy path of the frontend is not gated by this permission: denying it does not hide the interface.
