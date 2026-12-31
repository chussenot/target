---
title: backstage-plugin-target-backend
description: The Backstage backend plugin of TARGET for agents, its configuration, its actions, its client of the service with its errors, and how to work on it.
status: draft
updated: 2026-12-31
---

# backstage-plugin-target-backend

`@internal/backstage-plugin-target-backend`, plugin id `target`: the read-only actions an AI agent
reaches through the MCP Actions backend of a Backstage instance, for the release pinned in
`backstage/backstage.json`. The requirements are the spec `agent-tools` of the change
`agent-tools`; the decisions are ADR 0029 to 0033.

It registers the ten actions of the spec. How to install it in an instance and connect an agent is not
written yet: it is task 4.3 of the change.

## Configuration

```yaml
target:
  baseUrl: http://target.<namespace>.svc:8080
  token: ${TARGET_API_TOKEN}
```

`config.d.ts` marks the token secret: neither key reaches the browser. The proxy endpoint of the
[frontend plugin](../backstage-plugin-target/README.md) names the same service: the two are set apart.

## The actions

`registerReadAction` is the only function that registers one, so all of them:

- are marked read-only, and refuse an unknown parameter by its name before the service is called;
- are closed to a user without the permission `target.analysis.read`, which the package exports
  as `targetAnalysisReadPermission` for a policy. The registry checks it, and the function a
  second time. The policy is never asked about a static token ([ADR 0032](../../docs/explanation/decisions/0032-agent-authorization.md));
- hold at most 30,000 characters of compact JSON ([ADR 0033](../../docs/explanation/decisions/0033-agent-actions-and-answers.md)).
  Over it, the limit of the action is halved until the answer fits; what does not fit at 1 is refused with its
  size, its route, its command when there is one, and for some the tools that still answer. `listLimit` in the answer gives the parameter, the limit applied and whether the budget
  lowered it; `cut` gives the path, the number returned and the exact total of each list the plugin shortened;
- leave one record in the log of the plugin for each call that reaches them: the action, the
  principal, the snapshot, the duration, and the reason of a failure. No other parameter is logged.

| Action | Route | Limit | Left out or cut by the plugin |
|---|---|---|---|
| `get-snapshot` | `snapshots` | none | nothing |
| `get-coverage` | `coverage` | `listLimit`, 1 to 100, default 10 | every list of `data` is cut |
| `list-targets` | `targets` | `limit`, 1 to 25, default 10 | `facets`, `groups`, `rule` and `evidence` of a label; no row is cut |
| `get-dossier` | `dossier` | `listLimit`, 1 to 100, default 10 | `parts` and `ids` of a question and an unknown; `surfaces.apis` and `surfaces.resources` are cut |
| `get-neighbourhood` | `graph/neighborhood` | `limit`, 1 to 100, default 100 | nothing: the service shortens it |
| `find-path` | `graph/path` | none | nothing |
| `simulate-removal` | `whatif` | `listLimit`, 1 to 100, default 10 | every list of `data` is cut; `betweenness` is never computed |
| `list-proposals` | `proposals` | `listLimit`, 1 to 100, default 10 | every list of `data` is cut, except the reasons of an unread file |
| `get-proposal` | `proposal` | none | nothing: whole, or refused |
| `list-results` | `results` | `listLimit`, 1 to 100, default 10 | every list of `data` is cut; the answer names no snapshot |

To add one: a file in `src/actions/` that gives a name, a title, a description, the parameters,
the route with its query, the parameter that bounds its lists, and what is kept of the answer; a line in `src/actions/index.ts`.
`src/plugin.test.ts` then checks its description and its parameters with the others.

## The client

`createTargetClient` gives one function: a route, its query, the document the route answers with. A
call is one `GET`, with the token in the `Authorization` header alone. It is not repeated, not
cached, and follows no redirect. It waits 35 seconds, five more than the service gives a request,
and reads at most 8 MiB.

Every failure is an error of `@backstage/errors` that says to refine, to wait or to stop, and holds
no address, token, stack, cause or text of the service. `failureReason(error)` gives its reason, a
code for the log of the plugin.

| Answer of the service | Error | Tells the caller to |
|---|---|---|
| `invalid-parameter` | `InputError` | refine: the name of the parameter |
| `not-found`, `proposal-not-stored` | `NotFoundError` | refine |
| `snapshot-not-held`, `cursor-gone` | `NotFoundError` | refine: start again from `get-snapshot` |
| `busy` | `ServiceUnavailableError` | wait the seconds of `Retry-After` |
| `timeout`, `no-snapshot`; no connection, no whole answer in time | `ServiceUnavailableError` | stop, or try again later |
| `unauthorized`, `route-not-found`, `method-not-allowed`, `body-refused`, `internal`; any other status, a redirect, an answer too large, not JSON or not of the service | `ServiceUnavailableError` | stop: the operator must act |

## Layout

| Path | Holds |
|---|---|
| `config.d.ts`, `src/config.ts` | the schema of the configuration, and its reader |
| `src/plugin.ts`, `src/permissions.ts` | the plugin, and its one permission |
| `src/actions/` | `registerReadAction.ts`, `reduction.ts` with the budget, the parameters and the sentences actions share, and one file per action |
| `src/client/generated/openapi.ts` | the types of every API document, generated: never edited |
| `src/client/types.ts` | the routes the client reads, their queries and answers. No shape is written by hand |
| `src/client/client.ts`, `errors.ts` | the client, and its table of errors |
| `src/__testUtils__/service.ts` | a stand-in for `target serve`, over real HTTP on a loopback port |

## Working on it

```bash
mise run backstage        # install, the gates of both plugins, then the test application
mise run mcp-test         # a standard MCP client, the test application and a real `target serve`
mise run plugin-backend   # this plugin only: generated types, types, lint, tests, build
mise run plugin-types     # write the generated types of both plugins again
```

A test compares the table of errors with the problems of `crates/target-cli/src/serve/problem.rs`:
a new one fails it until the table says what a caller does about it.
