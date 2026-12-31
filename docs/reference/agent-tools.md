---
title: The tools for agents
description: The ten read-only tools an AI agent reaches through Backstage, with their parameters, their answers, their errors and their records.
audience: users, maintainers
status: active
updated: 2026-12-31
---

# The tools for agents

Ten tools of the backend plugin `target`, served over MCP by the MCP Actions backend of a Backstage instance.
Each reads one [route](http-api.md) of `target serve`, on declared dependencies. None writes, starts,
approves or applies anything, and none gives the Litmus package of a proposal.

| | |
|---|---|
| Endpoint | `/api/mcp-actions/v1/target` of the Backstage backend, Streamable HTTP, when `mcpActions.servers` has the entry `target`. The common endpoint `/api/mcp-actions/v1` serves them too, with the tools of every other plugin |
| Name | `target.get-snapshot`; Claude Code shows the model `mcp__<server>__target_get-snapshot` |
| Marks | `readOnlyHint` true, `destructiveHint` false |
| Whose access | a user needs the permission `target.analysis.read`; a static token needs the plugins `mcp-actions` and `target` among its restrictions, or no restriction |
| Whole graph | every caller allowed gets the same answers, whatever its catalog permissions |

<!-- begin: written from the registered actions, by `yarn reference` in plugins/backstage-plugin-target-backend -->

## The tools

"Is" gives the first sentence of the description an agent reads: the server gives it whole, with the list of the tools.

Shared by most, and named under each tool that takes it:

| Parameter | Is | Default | Accepts |
|---|---|---|---|
| `snapshot` | The id of the snapshot to answer from, as `get-snapshot` gave it: 64 lower-case hexadecimal characters. | none | 64 lower-case hexadecimal characters |
| `listLimit` | The most items given of each list. | `10` | 1 to 100 |

### `target.get-snapshot`

Snapshot served by TARGET. Reads `GET /api/v1/snapshots`. Takes `snapshot`.

### `target.get-coverage`

Coverage of the catalog. Reads `GET /api/v1/coverage`. Takes `listLimit` and `snapshot`.

### `target.list-targets`

Targets of the declared dependency graph. Reads `GET /api/v1/targets`. Takes `snapshot`.

| Parameter | Is | Default | Accepts |
|---|---|---|---|
| `sort` | The one dimension that orders the rows: the smallest value first, or the greatest first with a leading `-`. | `-blast-radius` | `blast-radius`, `-blast-radius`, `exposure`, `-exposure`, `fan-in`, `-fan-in`, `fan-out`, `-fan-out`, `depth-above`, `-depth-above`, `depth-below`, `-depth-below`, `betweenness`, `-betweenness`, `dependent-systems`, `-dependent-systems`, `dependent-owners`, `-dependent-owners` |
| `kind` | Keep the targets of one of these kinds. | none | 1 to 3 of: `component`, `api`, `resource` |
| `system` | Keep the targets that declare one of these systems. | none | 1 to 20 of: `kind:namespace/name` |
| `domain` | Keep the targets whose system declares one of these domains. | none | 1 to 20 of: `kind:namespace/name` |
| `owner` | Keep the targets that declare one of these owners. | none | 1 to 20 of: `kind:namespace/name` |
| `label` | Keep the targets that carry one of these labels. | none | 1 to 8 of: `cluster-coupling`, `cycle-member`, `fan-in-hub`, `fan-out-hub`, `potential-spof`, `shared-api`, `shared-resource`, `transit-point` |
| `q` | Keep the targets whose name or title holds this text, whatever the case. | none | text, at most 128 characters |
| `limit` | The most rows of the page. | `10` | 1 to 25 |
| `cursor` | The `nextCursor` of the page before, as it was given. | none | text, at most 512 characters |

### `target.get-dossier`

Dossier of one target. Reads `GET /api/v1/dossier`. Takes `listLimit` and `snapshot`.

| Parameter | Is | Default | Accepts |
|---|---|---|---|
| `ref` | The target: a component whose type is not excluded, an API or a resource of the snapshot. | required | `kind:namespace/name` |

### `target.get-neighbourhood`

Declared graph around an entity. Reads `GET /api/v1/graph/neighborhood`. Takes `snapshot`.

| Parameter | Is | Default | Accepts |
|---|---|---|---|
| `ref` | The centre: a component, an API or a resource of the snapshot. | required | `kind:namespace/name` |
| `depth` | How many declared edges away from the centre to go. | `1` | 1 to 3 |
| `direction` | Which way to go: `dependents`, towards what requires the centre; `dependencies`, towards what the centre requires; `both`, by default. | `both` | `dependents`, `dependencies`, `both` |
| `classes` | The classes of dependency followed and returned. | none | 1 to 4 of: `technical`, `infrastructure`, `api-consumption`, `api-provision` |
| `limit` | The most elements returned, nodes and edges together. | `100` | 1 to 100 |

### `target.find-path`

Declared path between two entities. Reads `GET /api/v1/graph/path`. Takes `snapshot`.

| Parameter | Is | Default | Accepts |
|---|---|---|---|
| `from` | The entity that requires: a component whose type is not excluded, an API or a resource of the snapshot. | required | `kind:namespace/name` |
| `to` | The entity required: a component whose type is not excluded, an API or a resource of the snapshot. | required | `kind:namespace/name` |

### `target.simulate-removal`

What changes in the declared graph without an entity or a dependency. Reads `GET /api/v1/whatif`. `remove` and `removeEdge` hold 1 to 50 removals together. Takes `listLimit` and `snapshot`.

| Parameter | Is | Default | Accepts |
|---|---|---|---|
| `remove` | The entities to leave out: components, APIs or resources of the snapshot. | none | 1 to 50 of: `kind:namespace/name` |
| `removeEdge` | The dependencies to leave out, their two ends staying. | none | 1 to 50 of: `source class target` |

### `target.list-proposals`

Stored experiment proposals. Reads `GET /api/v1/proposals`. Takes `listLimit` and `snapshot`.

| Parameter | Is | Default | Accepts |
|---|---|---|---|
| `ref` | Keeps the proposals made for this target, which is in the snapshot. | none | `kind:namespace/name` |

### `target.get-proposal`

One experiment proposal, stored or drafted. Reads `GET /api/v1/proposal`. `get-proposal` takes exactly one of `id`, `ref` and `edge`. Takes `snapshot`.

| Parameter | Is | Default | Accepts |
|---|---|---|---|
| `id` | The stored proposal to give. | none | the id of a proposal |
| `ref` | The target to draft for: a component whose type is not excluded, an API or a resource of the snapshot. | none | `kind:namespace/name` |
| `edge` | The dependency edge asked about, always answered by a refusal with its reason. | none | `source class target` |
| `label` | The label the draft is for, only with `ref` or `edge`. | none | `cluster-coupling`, `cycle-member`, `fan-in-hub`, `fan-out-hub`, `potential-spof`, `shared-api`, `shared-resource`, `transit-point` |

### `target.list-results`

Results of one experiment proposal. Reads `GET /api/v1/results`. Takes `listLimit`.

| Parameter | Is | Default | Accepts |
|---|---|---|---|
| `proposal` | The proposal whose results to list, stored or not. | required | the id of a proposal |

## Errors

In the words the caller reads. `ref` stands for the parameter at fault, `7` for the seconds of `Retry-After`, `62900` for the size, `listLimit` and `5` for the limit.

| When | Error | Message |
|---|---|---|
| `invalid-parameter` | `InputError` | Refine the call: the service refused the parameter `ref`. The description of the tool says what it accepts. |
| `not-found` | `NotFoundError` | Refine the call: the entity or the declared dependency edge it names is not in the snapshot. |
| `proposal-not-stored` | `NotFoundError` | Refine the call: no stored proposal has the id it names. `list-proposals` gives the ids. |
| `snapshot-not-held` | `NotFoundError` | Refine the call: the service no longer holds the snapshot it names. Start again from `get-snapshot`. |
| `cursor-gone` | `NotFoundError` | Refine the call: the service no longer holds the snapshot of its cursor. Start again from `get-snapshot`, then from the first page. |
| `busy` | `ServiceUnavailableError` | Wait 7 seconds, then call again: the TARGET service is busy. |
| `timeout` | `ServiceUnavailableError` | Stop, or try again later: the TARGET service is unavailable. It did not finish the answer in its own time. |
| `no-snapshot` | `ServiceUnavailableError` | Stop, or try again later: the TARGET service is unavailable. It has not loaded a snapshot yet. |
| `unauthorized`, `route-not-found`, `method-not-allowed`, `body-refused`, `internal`, an answer that is not one of the service | `ServiceUnavailableError` | Stop: the TARGET service is unavailable, and calling again does not help. The operator of the instance finds the reason in the log of the plugin. |
| `invalid-parameter`, for a component of an excluded type | `InputError` | Refine the call: `ref` names a component of an excluded type, which this tool does not take. `analysis.excludedTypes` of `get-snapshot` names the types. `get-neighbourhood` and `simulate-removal` take it. |
| values longer than the 16 KiB of a request | `InputError` | Refine the call: its values are too long together for one request. Give fewer values, in more than one call. |
| no whole answer within 35 seconds | `ServiceUnavailableError` | Stop, or try again later: the TARGET service is unavailable. It did not answer in time. |
| no answer that fits within 50 seconds, the limit being halved | `InputError` | Refine the call: no answer that fits came in time. Ask for less at once, with a smaller `listLimit`: 5 or fewer. |
| no connection | `ServiceUnavailableError` | Stop, or try again later: the TARGET service is unavailable. It cannot be reached. |
| an answer over the budget that nothing shortens | `InputError` | Refine the call: its answer holds 62900 characters at its smallest, and a tool gives at most 30000. It is whole at the route `GET /api/v1/dossier` of the TARGET service, and from the command `target dossier <ref> --format json`. |

<!-- end -->

Three refusals are not in the table:

- a parameter that is unknown, badly formed or out of its bounds: `InputError`, "Refine the call", with its name, and the service is not called;
- a tool the caller may not use: absent from the list, and `NotFoundError` in the words of the instance;
- no valid credentials: the connection is refused with `401`.

No error holds an address, a token or a stack. No call is repeated on the caller's behalf.

## Answers

The document of the route, with every value at its place, less what is left out or cut:

| Tool | Always left out | Cut to the limit by the plugin |
|---|---|---|
| `get-coverage` | | every list of `data` |
| `list-targets` | `facets`, `groups`, `rule` and `evidence` of a label | nothing: the service gives fewer rows, and a cursor |
| `get-dossier` | `parts` and `ids` of a question and of an unknown | `surfaces.apis`, `surfaces.resources`; the service cuts the other lists that stand beside a count |
| `get-neighbourhood` | | nothing: the service gives fewer nodes and edges |
| `simulate-removal` | | every list of `data`; `betweenness` is never computed |
| `list-proposals` | | every list of `data`, except the reasons of an unread file |
| `list-results` | | every list of `data` |
| `get-snapshot`, `find-path`, `get-proposal` | | nothing: whole, or refused |

An answer holds at most 30,000 characters of compact JSON. Over it, the limit is halved until the answer fits.
An answer with a limit adds two fields:

| Field | Holds |
|---|---|
| `listLimit` | `parameter`, the name of the limit; `applied`, its value; `loweredByBudget`, whether the budget lowered it |
| `cut` | for each list the plugin cut: its `path`, the number `returned` and the exact `total`. For more than 1,000 unread files of `list-proposals`, which the service may not list whole, `atLeast` stands in place of `total`, and the last file listed, which says how many come after it, is kept |

Every answer names its snapshot, except that of `list-results`, whose route depends on none. With it
comes `snapshot.catalogUrl`, the address the catalog was read from: often an internal one.

## Records

| Where | Holds | Does not hold |
|---|---|---|
| the log of the plugin `target` | each call that reached a tool: `action`, `principal`, `snapshot`, `durationMs`, and the `reason` of a failure | any other parameter; the subject of a static token, seen as `plugin:mcp-actions` |
| the audit events `mcp-actions.tool-execution` of the MCP Actions backend | each call over MCP, those refused for the permission or a parameter included: the subject of the token or the user, the tool, the outcome | a call made straight to the endpoint of the registry |

To connect an agent: [Connect an AI agent](../how-to/connect-an-agent.md). Why these ten, and why this budget:
[ADR 0033](../explanation/decisions/0033-agent-actions-and-answers.md).
