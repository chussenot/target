---
title: "TARGET change brief: tools for agents through MCP"
description: "Source of intent for exposing TARGET to AI agents as read-only MCP tools, registered with Backstage's Actions Registry. Amends ADR 0003."
audience: contributors, maintainers
status: active
updated: 2027-01-01
---

# TARGET change brief: tools for agents through MCP

This brief extends [the build brief](brief.md). It is committed as `docs/explanation/brief-mcp.md`. Read `CLAUDE.md`, the build brief, [the status](../reference/status.md) and this page at the start of every session.

It was written against commit `3f68d19`, tool version 0.3.1. Section 2 lists what the repository says today. Verify it; where the repository differs, the repository is right. The process, conventions, agents and harness of the repository apply as they are. This page says only what is new.

## 0. Operator inputs

A blank cell means "use the default". Ask only when a blank blocks you.

| Input | Value | Default when blank |
|---|---|---|
| Backstage version of the instance that will host this | | the pin of the test app, 1.58.0 |
| That instance already runs the MCP Actions backend | | unknown: design for an instance that does, and install it in the test app, which does not |
| How agents authenticate to that instance | | whatever it already uses. In the test app: a static external access token |
| Who may read TARGET through MCP | | every authenticated principal the instance's permission policy allows (§5.4) |
| Budget of one tool response | | 10,000 tokens, the size at which Claude Code warns; measured in characters as a stand-in |
| npm scope of the new package | | `@internal`, as the frontend plugin |
| When to start | now, decided on 2027-01-01: Phases 1 to 3, up to the design gate, while `experiment-proposals` keeps its last task, 6.6, open | after the change `experiment-proposals` is archived |
| Design gate (§9) | | on |

## 1. Intent

Make TARGET's structural analysis available to AI agents as MCP tools, through Backstage.

**TARGET owns the structural intelligence. Backstage is the identity and integration boundary. MCP is how agents reach it.** The result is a small, read-only set of tools over the existing HTTP API, not a second TARGET.

Questions an agent must be able to answer, and nothing more in this version:

1. Which targets have the largest blast radius?
2. Why does this target carry the label "Potential SPOF"?
3. What does this entity require, and what requires it?
4. Which resources and APIs are shared across systems, domains or owners?
5. What changes, structurally, if this entity or this dependency is removed?
6. Which declared path connects two entities?
7. Which targets are transit points?
8. Which targets deserve an investigation first?
9. What experiment proposals exist, and what do they say?
10. What is missing before an experiment on this target could be prepared?

## 2. What the repository says today

Pointers to verify, not conclusions to trust.

- **There is no TARGET backend plugin.** One package exists, `plugins/backstage-plugin-target`, a frontend plugin. It calls `target serve` through the Backstage proxy, `GET` only, with a bearer token the proxy injects ([ADR 0003](decisions/0003-plugin-and-proxy.md)).
- The test app, `backstage/`, is Backstage 1.58.0. Its backend runs the app, auth with the guest provider, catalog and proxy plugins. No MCP plugin, no MCP SDK anywhere.
- The contract of the service is `openapi/target.openapi.json`. The frontend plugin generates its types from it and `check` compares them.
- The routes: `/api/v1/snapshots`, `snapshots/diff`, `coverage`, `targets`, `dossier`, `whatif`, `graph/overview`, `graph/neighborhood`, `graph/path`, `proposal`, `proposal/package`, `proposals`, `results` ([HTTP API](../reference/http-api.md)).
- The API already bounds its answers: `targets` in pages of 1 to 500 with a cursor and a text filter `q`; `dossier` lists cut by `listLimit`; a neighbourhood of depth 3 at most and 500 elements at most, with `truncated` and `hiddenNeighbors`; a what-if of 1 to 50 removals, two at a time, a third answered `busy` with `Retry-After`.
- Every answer names its snapshot, and `snapshot=<id>` pins the one served or the one served before.
- Every signed-in Backstage user sees the whole graph: the service reads the catalog with a service token and catalog permission policies do not apply ([ADR 0008](decisions/0008-service-token-visibility.md)).
- Proposals are files, read by the service and never written by it. The route `proposal/package` gives the Litmus resources of a complete stored proposal.

## 3. What this changes in the existing intent

| Existing rule | Effect of this change |
|---|---|
| No custom Backstage backend plugin (ADR 0003) | **Amended.** A backend plugin appears, for agents. The frontend plugin keeps the proxy. Record it in a new ADR |
| The service answers `GET` only | Unchanged. No route is added unless the gate approves a gap (§6) |
| Every signed-in user sees the whole graph (ADR 0008) | Unchanged, and now true of agents. This change does not solve it and must not pretend to (§5.4) |
| TARGET never executes, and offers no control that does | Unchanged. Every tool is read-only. The Litmus package is not exposed (§5.8) |
| No score (ADR 0012) | No "severity", no "risk level", in any tool, parameter or description |
| The wording rules of the build brief | They bind tool descriptions and outputs: declared, upper bound, "Potential SPOF". An outcome supports or contradicts a hypothesis |

**Vocabulary.** Use [the glossary](../reference/glossary.md). A *finding* is something the ingest noticed about the catalog. What an agent asks about is a **target**, its **labels**, its **dossier**, a **proposal**. Tool names, parameters and descriptions use those words.

## 4. The decision that shapes everything

**Register actions with Backstage's Actions Registry. Do not build an MCP server.**

1. **Actions Registry** (default). A new TARGET backend plugin registers read-only actions. Backstage's MCP Actions backend serves registered actions as MCP tools: the endpoint, the Streamable HTTP transport, the sessions and the authentication of MCP clients are its work, not ours. No MCP SDK in TARGET's code. An action `list-targets` of plugin `target` becomes the tool `target.list-targets`.
2. An MCP server inside the plugin, with the official SDK. TARGET would own a transport, a session lifecycle and an authentication path, beside the ones the instance already has. More code, more surface, a second MCP endpoint.
3. MCP in the Rust service. It would bypass Backstage's identity. Rejected.

What option 1 costs, to record as a risk: the registry is imported from an `alpha` entry point and can change between Backstage versions. Pin it.

Two consequences:

- The protocol is upstream's. Initialization, capability negotiation, tool discovery and session handling are verified once, end to end, and not re-tested here.
- An action of the registry is not a Scaffolder action. The registry is the shared layer that MCP clients, and other Backstage features, can consume. Logic sits in plain functions the actions call, so nothing binds it to one way of being invoked.

Overturn this only with evidence from the pinned version, in an ADR, at the gate.

## 5. Design

### 5.1 Packages

- `plugins/backstage-plugin-target-backend`: a backend plugin with the plugin id `target`, on the backend system the test app uses. It registers actions. It needs no HTTP route of its own in this version.
- One client of the TARGET service, generated from `openapi/target.openapi.json` as the frontend plugin's types are. No hand-written type. Decide in an ADR between a shared package and a second generation; price both.
- Nothing computes in TypeScript what the service computes. An action calls one route and returns its `data`, reduced where §5.5 says so.

### 5.2 Configuration

The backend plugin reads the address of the service and its bearer token from the Backstage configuration, with a configuration schema that marks the token secret. The proxy endpoint names the same service for the frontend: two places, said so in the documentation. Do not unify them in this change.

### 5.3 The actions

Ten, one per route. Challenge the list; do not grow it past the questions of §1.

| Action | Route | Answers |
|---|---|---|
| `get-snapshot` | `snapshots` | which snapshot is served, when it was ingested, by which tool version, under which analysis configuration |
| `get-coverage` | `coverage` | how complete the catalog is, and what was excluded |
| `list-targets` | `targets` | one page of targets: by name, kind, system, domain, owner, label; sorted by a dimension |
| `get-dossier` | `dossier` | one target: why it is labelled, its impact, its exposure, the surfaces to probe, the questions, the unknowns, the confidence |
| `get-neighbourhood` | `graph/neighborhood` | what an entity requires and what requires it, one to three steps away |
| `find-path` | `graph/path` | the shortest declared dependency path from one entity to another |
| `simulate-removal` | `whatif` | what removing entities or declared dependency edges changes, on a copy |
| `list-proposals` | `proposals` | the stored proposals and their three facts, for one target or all |
| `get-proposal` | `proposal` | one stored proposal; or the draft for a target, or its refusal: what is known and what is missing |
| `list-results` | `results` | the results attached to a proposal |

| Question of §1 | Actions |
|---|---|
| 1, 7, 8 | `list-targets` sorted or filtered by label, then `get-dossier` |
| 2 | `get-dossier` |
| 3 | `get-neighbourhood` |
| 4 | `list-targets` with the labels of shared resources and shared APIs |
| 5 | `simulate-removal` |
| 6 | `find-path` |
| 9 | `list-proposals`, `get-proposal`, `list-results` |
| 10 | `get-proposal` for the target |

Every action is marked read-only with the attributes the pinned registry offers.

### 5.4 Authorization

- No anonymous call. The MCP Actions backend authenticates the caller; an action never takes an identity from its input.
- The plugin defines **one** permission, named by Backstage's convention. Every action checks it through one function, with the credentials the registry hands it. If the pinned registry can hide actions from a caller that lacks a permission, use that too.
- A static token for agents is restricted to the plugins it needs, never left unrestricted.
- **No filtering by entity.** A caller that may read TARGET reads the whole graph, as in the plugin today. Say so in the documentation, in the security model, and in the description of the MCP server. Tests of "namespace isolation" would test something that does not exist: do not write them.
- Filtering by the caller's catalog permissions would change what the analysis means, since a hidden entity still shapes every count. It is a separate decision, outside this change.

### 5.5 Responses

- The route's `data`, with the snapshot id and ingestion time in every answer.
- Under the budget of §0. Defaults are smaller than the API's: a page of targets, the lists of a dossier, a neighbourhood. An action may drop fields to fit; it never recomputes, reorders or summarizes them.
- Nothing is cut silently. A cut answer says what was cut, the exact count, and the parameter that continues.
- Every action takes an optional `snapshot`. An agent that passes the id it first received reads one state of the catalog across calls. An id that is no longer available is an error that says to start again from `get-snapshot`.
- Entity titles and API operation names come from the catalog and are written by whoever registers an entity. They travel as data fields, never inside a sentence the tool writes.
- Strict input schemas: entity refs in canonical form `kind:namespace/name`, enumerations for labels, classes, directions and sort keys, bounded integers, every parameter described.

### 5.6 Descriptions

A description is the only thing an agent reads before choosing a tool. Each one says what the tool answers, what it returns, what it does not say, and which sibling to use instead. It states facts and does not give the agent orders.

Carry the reading rules where they matter:

- `list-targets`, `get-dossier`: a label is structural and declared; "Potential SPOF" says nothing of replicas or failover; a blast radius is an upper bound.
- `simulate-removal`: a computation on a copy of the declared graph. Nothing is removed anywhere, and it is not a forecast of an outage.
- `get-proposal`: TARGET drafts and never runs an experiment; a draft is usually incomplete.

### 5.7 Protection of the service

- A timeout on every call to the service, and cancellation passed on where the pinned version supports it.
- The service already bounds concurrent what-ifs. `busy` becomes an error that names the delay to wait. The plugin does not retry on the agent's behalf.
- No cache. The service already holds the analysis of the snapshots it serves.
- Each call is logged with the principal, the action, the snapshot and the duration, through the logging or audit service the pinned version offers. No parameter value that could be a secret, no token.

### 5.8 Not in this version

- The Litmus package of a proposal. Handing ready-made resources to an agent is a decision about who applies them, not a read.
- Validating a proposal the agent supplies. No route does it: it is a command today.
- Betweenness recomputed in a what-if.
- The snapshot diff and the overview, unless a question of §1 turns out to need one.
- Any write. MCP resources and prompts.

## 6. Gaps

If a question of §1 cannot be answered from a route, do not answer it in TypeScript. Write the gap down: the question, the route that comes closest, the smallest change to the service that would close it, its cost. Raise it at the gate.

Two suspects to measure first, on `fixtures/backstage/real-catalog`:

- The neighbourhood of the most required target. 500 elements may be several times the budget, and the route takes no limit.
- `list-targets` finds targets only. Whether an agent needs to find a System, a Domain or a Group by name is a question for the design, not an assumption.

## 7. Verification

- **Parity.** For every action, on fixtures, the answer equals the `data` of its route for the same parameters, apart from the documented reduction.
- **Budget.** On the real catalog fixture, every action called on the largest hub answers under the budget, or cut and saying so.
- **Authorization.** A call without credentials is refused. A principal without the permission is refused by every action. A restricted static token reaches these actions and nothing else.
- **Errors.** An unknown entity, an invalid parameter, a snapshot gone, the service down, `busy` and `timeout` each give an error that says whether to refine, wait or stop. No stack trace, no address, no token.
- **End to end.** The test app with the MCP Actions backend, the new plugin and `target serve` on a fixture. A standard MCP client connects, lists the ten tools, and walks one workflow: snapshot, targets, dossier, neighbourhood, removal, proposal. The MCP SDK may be a development dependency of this test, never of the plugin.
- **No analysis in TypeScript.** The independent review reads every action for it.
- The existing plugin and its end-to-end tests pass unchanged.
- Nothing depends on a production instance.

## 8. Documentation

- A reference page of the tools: name, what it answers, parameters, the shape of the answer, the errors. Generated from the registered schemas if that is cheap, and checked like the other generated files.
- A how-to: install the plugin, configure it, connect an agent. The Claude Code example is one that was run against the test app, with the transport and the authentication it really used.
- The security model of [the architecture](architecture.md#8-security-model): who can read what, through which path, and the limit of ADR 0008 restated for agents.
- The ADRs of §9, the risks, the plugin page, the README and the changelog.

## 9. Process

Build brief §12 and §14 apply, with the agents and the guides of the repository.

**Phase 1. Discovery.** No code. One study answering §10, on the pinned version, with what was run. Check §2.

**Phase 2. Design.** Update the architecture. ADRs: the backend plugin and the amendment of ADR 0003; the Actions Registry over an own MCP server; the client and its types; authorization and the limit kept; the action list.

**Phase 3. OpenSpec and Beads.** One change, `agent-tools`. One new capability of the same name; `http-api` is modified only if the gate approves a gap. Every task is one bead, traces to a requirement and names its verification.

**Design gate.** The next free gate number, as build brief §12.2 describes, plus the gaps of §6 and the list of what will not be built. Stop.

**Phase 4. Implementation**, after approval:

| Slice | Delivers |
|---|---|
| 1. Plugin and one action | the package, the configuration, the client, `get-snapshot`, the permission, the test app serving it over MCP |
| 2. Reading the analysis | `get-coverage`, `list-targets`, `get-dossier`, `get-neighbourhood`, `find-path` |
| 3. What-if and proposals | `simulate-removal`, `list-proposals`, `get-proposal`, `list-results` |
| 4. Verification | parity, budget, authorization, end to end, the documentation, the independent review |

## 10. Questions for the study

Closed questions, answered on the pinned Backstage version from its documentation and source, and by running the test app.

1. The Actions Registry: how an action is registered, what an action receives (credentials, cancellation, logger), which attributes exist, whether an action can carry a permission that hides it, how an output schema is used, which error classes reach the caller and how.
2. The MCP Actions backend: its endpoints, its transport, the protocol version it speaks, how it names tools, how it returns an action's output (structured, text, or both), what it does with attributes, how a focused server for one plugin is configured, and what instructions it can give a client.
3. Authentication of MCP clients at the pin: what a static external access token needs, what sign-in by a user needs, and which of the two the test app can exercise with the guest provider.
4. What a user principal and a service principal look like inside an action, and how each is authorized with the permission framework. What an instance without a permission policy answers.
5. Whether other Backstage features can call registered actions at the pin. It decides how true "registered once, used by several" is.
6. How a backend plugin and its registered actions are tested at the pin.
7. Claude Code: how it connects to a Streamable HTTP server with a bearer token and with sign-in, and its limits on tool output. From its current documentation, not from memory.
8. The logging and audit services available to a backend plugin.

## 11. Done when

1. A standard MCP client connected to the test app discovers ten tools named `target.<action>` and nothing of TARGET's is served by an MCP endpoint of our own.
2. Each question of §1 is answered by the workflow of §5.3 on a fixture.
3. Every answer names its snapshot, fits the budget or says it was cut, and equals its route.
4. No call succeeds without credentials or without the permission.
5. No analysis is computed outside the Rust service.
6. The frontend plugin behaves as before.
7. The documentation holds a client configuration that was run.
8. OpenSpec, Beads and the status agree.

## Appendix A. Pointers checked on 2027-01-01

Starting points, not authority. Re-verify on the pinned version.

- Actions Registry, an alpha core service: actions with a name, a title, a description, a schema, attributes and an optional visibility permission; errors from `@backstage/errors` reach callers. https://backstage.io/docs/backend-system/core-services/actions-registry
- MCP Actions backend: serves registered actions as MCP tools at `/api/mcp-actions/v1`, over Streamable HTTP; plugins are listed under `backend.actions.pluginSources`; focused servers under `mcpActions.servers`; static tokens with access restrictions, or sign-in. https://backstage.io/docs/ai/mcp-actions
- Golden path, "Exposing Plugin Actions through MCP": the action `todo:list-for-entity` is the tool `todo.list-for-entity`; one authorization function shared by HTTP and MCP. https://backstage.io/docs/golden-path/plugins/integrations/actions-mcp
- The registry does not enforce permissions by itself: each action checks.
- Claude Code warns when an MCP tool output passes 10,000 tokens and limits it to 25,000 by default.
