---
title: "ADR 0030: Register actions with Backstage, build no MCP server"
description: "Confirms change brief §4 on Backstage 1.58.0."
audience: contributors
status: proposed
updated: 2026-12-31
---

# ADR 0030: Register actions with Backstage, build no MCP server

## Context

Three ways to reach agents are priced in [the change brief](../brief-mcp.md) §4. The first was run end to end with a
standard client ([the study](../studies/actions-registry-and-mcp.md)).

## Decision

Register read-only actions with the Actions Registry. The MCP Actions backend serves them. TARGET holds no MCP
code; the MCP SDK is a development dependency of one test. The documentation configures a focused server,
`mcpActions.servers.target`, whose filter keeps `target:*` and whose description states who reads what.

## Alternatives

| Option | Price |
|---|---|
| Actions Registry (chosen) | An `alpha` entry point, which can change at each Backstage bump; no cancellation; answers sent twice |
| Own MCP server in the plugin | A transport, sessions and an authentication path to build and secure, beside those of the instance |
| MCP in the Rust service | No identity of Backstage |

## Consequences

- The versions are pinned exactly; a bump of Backstage runs the end-to-end test of the tools (R64).
- Other callers of registered actions, such as the scaffolder, reach the same actions. Nothing is built for them.
