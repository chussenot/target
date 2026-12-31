---
title: backstage-plugin-target-backend
description: The Backstage backend plugin of TARGET for agents, its configuration, its client of the service with its errors, and how to work on it.
status: draft
updated: 2026-12-31
---

# backstage-plugin-target-backend

`@internal/backstage-plugin-target-backend`, plugin id `target`: the read-only actions an AI agent
reaches through the MCP Actions backend of a Backstage instance, for the release pinned in
`backstage/backstage.json`. The requirements are the spec `agent-tools` of the change
`agent-tools`; the decisions are ADR 0029 to 0033.

**It registers no action yet**: the package exports nothing. What exists is the configuration and
the client the actions will call.

## Configuration

```yaml
target:
  baseUrl: http://target.<namespace>.svc:8080
  token: ${TARGET_API_TOKEN}
```

`config.d.ts` marks the token secret: neither key reaches the browser. The proxy endpoint of the
[frontend plugin](../backstage-plugin-target/README.md) names the same service: the two are set apart.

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
| `src/client/generated/openapi.ts` | the types of every API document, generated: never edited |
| `src/client/types.ts` | the routes the client reads, their queries and answers. No shape is written by hand |
| `src/client/client.ts`, `errors.ts` | the client, and its table of errors |
| `src/__testUtils__/service.ts` | a stand-in for `target serve`, over real HTTP on a loopback port |

## Working on it

```bash
mise run backstage        # install, the gates of both plugins, then the test application
mise run plugin-backend   # this plugin only: generated types, types, lint, tests, build
mise run plugin-types     # write the generated types of both plugins again
```

A test compares the table of errors with the problems of `crates/target-cli/src/serve/problem.rs`:
a new one fails it until the table says what a caller does about it.
