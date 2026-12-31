# Proposal

## Why

The analysis of TARGET is read by people, in the plugin and the command line. An AI agent asked
"what breaks if this goes away?" has no way to it but the HTTP API, with a token of its own and
answers of up to 681,331 characters. Intent is in `docs/explanation/brief-mcp.md`; the design is
`docs/explanation/architecture.md` §13 and ADRs 0029 to 0033, approved at Gate 4 on 2026-12-31
(`docs/explanation/reviews/gate-4.md`).

## What Changes

- A Backstage backend plugin registers ten read-only actions, one per route of the service. The
  MCP Actions backend of the instance serves them as the tools `target.<action>`.
- One permission, `target.analysis.read`, for users; the plugin restriction for static tokens.
- Answers under 30,000 characters: fixed fields dropped, lists cut with
  their exact totals, an answer that still does not fit withheld with its size.
- **One amendment of intent** (ADR 0029): ADR 0003 refused a backend plugin.
- **One gap, approved at Gate 4**: `limit` on the neighbourhood route.

## Capabilities

### New Capabilities

- `agent-tools`: the ten tools, who may call them, their answers, errors, descriptions and log.

### Modified Capabilities

- `http-api`: the requirement "Neighborhood cap and truncation marker" gains an optional `limit`, 1 to 500,
  default 500. It is the gap Gate 4 approved; task 2.1 builds it.

## Not built

- An MCP server, a transport or a session of TARGET's own; MCP resources and prompts.
- Any write, and the Litmus package of a proposal.
- Validation of a proposal the agent supplies; betweenness recomputed in a what-if.
- The snapshot diff and the overview: no question needs them.
- Filtering by entity or by the catalog permissions of the caller.
- A search of Systems, Domains or Groups by name: the catalog plugin has an action for it.
- A shared package of types; a cache; a retry.

## Impact

- One new package, `plugins/backstage-plugin-target-backend`, scope `@internal`.
- The test application gains the MCP Actions backend and the new plugin, pinned to Backstage 1.58.0.
- The MCP SDK as a development dependency of the end-to-end test.
- A new task of the harness, outside `check`. The code of the frontend plugin does not change;
  its generated types do, with task 2.1.
