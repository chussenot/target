---
title: "Actions Registry and MCP"
description: "Phase 1 of the agent-tools change: how Backstage 1.58.0 registers actions, serves them over MCP and authorizes the caller, and how large the answers of TARGET are for an agent."
audience: contributors
status: complete
updated: 2026-12-31
---

# Actions Registry and MCP

## Question

The eight questions of [the change brief](../brief-mcp.md) §10, and the two suspects of its §6.

## Method

Read the installed packages, then ran a backend with three actions of a plugin `target` behind the
MCP Actions backend, called by the client of the MCP SDK as four principals, in five configurations.
Measured the routes of `target serve` 0.3.1 on `real-catalog`, on 166 hubs. Code:
[`spikes/mcp-actions`](../../../spikes/mcp-actions/README.md).

A second run, on 2026-12-31 before [Gate 4](../reviews/gate-4.md) was answered, took the three points its
packet had reasoned without running: five actions, eight principals, the proxy endpoint of the frontend
plugin in front of `target serve`, and a second backend plugin, under a policy that allows and one that denies.

§2 of the change brief was checked against the repository at `3f68d19`: it holds, with one addition.
The five exceptions to the envelope: a dossier has no `data`, and `results` names no snapshot.

Versions: `backend-defaults` 0.20.0, `backend-plugin-api` 1.12.1, `plugin-mcp-actions-backend` 0.2.5,
`plugin-permission-node` 0.11.7, MCP SDK 1.32.3, protocol 2025-11-25.

## Evidence

**1. The registry (read, run).** `actionsRegistryServiceRef`, from `backend-plugin-api/alpha`.

- An action receives `input`, `secrets`, `credentials` and `logger`, and nothing else: **no
  cancellation signal**.
- Attributes: `readOnly`, `destructive`, `idempotent`. Destructive is the default unless `readOnly`.
- `visibilityPermission` hides an action from the list **and** refuses its call, with
  `NotFoundError`. So the registry does enforce that permission, against Appendix A of the brief.
- Schemas are zod v3. The input is validated, a strict object refuses unknown keys. An output schema is
  required and validated, but the MCP backend does not send it to the client.

**2. The MCP Actions backend (run).** `/api/mcp-actions/v1`, and `/v1/<key>` per entry of
`mcpActions.servers`, each with a name, a description, instructions and a filter on action ids.

- Streamable HTTP, stateless; `GET` and `DELETE` answer 405.
- Tools are named `target.<action>` by default. Attributes become the MCP annotations.
- **Each answer is sent twice**, as text and as `structuredContent`: 60,000 characters gave 120,084.
- Nine error classes of `@backstage/errors` reach the caller as `Name: message`. Any other error gives
  a JSON-RPC error, "Request failed with 500", without its message.
- A plugin missing from `backend.actions.pluginSources`, or one that refuses, gives an empty list and
  a warning in the log.

**3 and 4. Who calls (run).**

| Caller | What the action sees | Decided by |
|---|---|---|
| User signed in (guest) | the user, with `plugin:mcp-actions` as actor | the permission policy |
| Static token | `plugin:mcp-actions`; **the subject of the token is lost** | the token's restrictions only |
| No credentials | not reached: 401 | the MCP backend |

| Case | Result |
|---|---|
| Policy denies, user | gated tools absent, call answers "not found" |
| Policy denies, static token | **allowed**: the policy is never asked about a service |
| Token restricted to `mcp-actions` and `target` | tools served |
| Token restricted to `mcp-actions` only | no tool |
| Token restricted to `target` with a permission name | no tool over MCP: such a grant "cannot be delegated" |
| `permission.enabled: false` | every authenticated user allowed |
| Permissions on, no policy module | the backend does not start |

The registry is also an HTTP endpoint of the plugin, `/api/target/.backstage/actions/v1`: the same
credentials call the actions there without MCP, under the same checks. Stack traces appear in 401
bodies in development, not with `NODE_ENV=production`.

Sign-in of an MCP client needs `auth.clientIdMetadataDocuments` or `auth.staticClients`, and the
frontend plugin `@backstage/plugin-auth` (read, not run). The test application can exercise a static
token, and a user token taken from the guest provider; not the sign-in of a client.

**3 and 4, the second run.** Each caller against the tools over MCP, the registry endpoint of the plugin
(an action that checks the permission itself), and the proxy endpoint `/api/proxy/target`, configured
as the frontend plugin has it, with `credentials: require`:

| Caller | Tools over MCP | Registry endpoint | Proxy endpoint |
|---|---|---|---|
| Token restricted to `mcp-actions` and `target` | served | 200 | 403 |
| **Token without restrictions** | **served** | 200 | **200** |
| Token restricted to `mcp-actions` | none | 403 | 403 |
| Token restricted to `target` by the name of the permission | none | 200 | 403 |
| Token restricted to `proxy` | refused | 403 | 200 |
| Token restricted to `catalog` | refused | 403 | 403 |
| User, the policy allows | served | 200 | 200 |
| **User, the policy denies** | gated tools absent | 403 | **200** |
| Another backend plugin, with its own credentials | not its path | lists the four, calls a gated one and one that checks | not run |
| No credentials | 401 | 401 | 401 |

Under the policy that denies, only the row of the user differs. The two policies were asked 30 times
in all, each time about the user, never about a token or a plugin. The fifth action, left out by the
configuration, is in no list.

- **A token without restrictions gets the tools, and gains nothing by them** where the proxy endpoint is
  configured: it already reads every route of the service there, as a user the policy denies does.
  The permission decides who uses the tools, not who reads the graph.
- A token restricted to `mcp-actions` and `target` is the opposite case: the proxy refuses it, so the
  tools are its only way to the graph.
- Another backend plugin of the instance lists and calls the actions as `plugin:<its id>`, under either policy.
- An action sees the type of its caller. One written to answer users only refused both static tokens
  with `NotAllowedError` and answered the user.
- `backend.actions.filter.exclude` of the instance leaves an action out, with no code of the plugin: it
  is not listed, a call over MCP answers "not found", and the registry endpoint answers 404.

**5. Other callers (read, one run).** The scaffolder backend 4.3.2 and the actions module of the
Backstage command line 0.1.6 use the same service, `actionsServiceRef`. A plugin of the spike that
uses it was run: the last row but one of the table above.

**6. Tests (read).** `actionsRegistryServiceMock` calls an action with chosen credentials;
`startTestBackend` with its factory gives the real registry over HTTP.

**7. Claude Code (its documentation, read).** `claude mcp add --transport http <name> <url> --header
"Authorization: Bearer ..."`, or `.mcp.json` with `${VAR}` in `headers`; `claude mcp login` signs in.
It warns above 10,000 tokens, limits at 25,000 (`MAX_MCP_OUTPUT_TOKENS`), and saves a text result over
50,000 characters to a file. Descriptions and server instructions are cut at 4,096 characters. Not
covered: a dot in a tool name, and which of the two copies of an answer is counted.

**7b. Claude Code 2.1.358, connected (run, 2026-12-31, task 1.4).** To the server `target` of the test
application, with a static token restricted to `mcp-actions` and `target`, in front of a stand-in for
the service whose answer had a known size. A first run: 2,032 characters of compact JSON.

- The tool `target.get-snapshot` is `mcp__target__target_get-snapshot` for the model: the dot becomes `_`.
- The model received **one copy**: the `tool_result` was one string of 2,032 characters. The backend had
  sent the answer twice, in `content` and in `structuredContent`; the client kept both in its own record.
- The next request added 661 tokens, the call included.

A second answer, of **29,883 characters**: 25 recorded rows of `targets` without `rule` and `evidence`,
a marker in its first field and one in its last.

- **It arrived whole**, as one copy, identical to what was sent; the model gave back both markers. No
  file, no cut, and no warning to the model, on stderr or in the debug log.
- The next request added **13,230 tokens**, the call included: **2.26 characters a token**, not 3. So 30,000 characters
  are about 13,300 tokens, past the 10,000 at which the documentation says it warns, and about half of the
  25,000 at which it limits.
- Two copies would be about 26,000 tokens, over that limit, and the answer passed: this suggests that the
  check counts one copy. It does not prove it: how the client estimates tokens was not seen.
- **Not observed:** the size at which an answer is cut or saved to a file, so the margin above 30,000; and the
  warning at 10,000 tokens, which an interactive session may show. A run meant for 45,000 characters sent the
  29,883 again, by a mistake of the test, with the same result. The code in the binary is compiled: only its
  messages could be read ("Large MCP response", "exceeds maximum allowed tokens"), not the computation.

**8. Audit (run).** The MCP backend records an audit event per call with the subject of the token and the
tool name. `coreServices.auditor` and the logger are available to the plugin.

**Sizes, in characters of compact JSON.** "Reduced" is the rule of
[ADR 0033](../decisions/0033-agent-actions-and-answers.md), under 30,000 characters.

| Action | Largest, as served | Largest, reduced |
|---|---:|---:|
| `get-coverage` | 681,331 | 18,431 |
| `list-targets`, 10 rows | 54,933 | 12,624 |
| `list-targets`, 25 rows | 113,523 | 28,107 |
| `get-dossier` | 58,945 | 29,114, with `listLimit` down to 2 |
| `simulate-removal` | 97,239 | 6,885 |
| `get-neighbourhood` | 126,210 | needs the service |
| `get-proposal`, draft or refusal | 5,692 | not needed |
| `find-path`, 15 nodes | 2,596 | not needed |
| `get-snapshot` | 803 | not needed |
| `list-proposals`, one stored | 1,386 | lists cut |

**Sizes of the actions as built (run, 2026-12-31, tasks 2.3 to 2.5).** The registered actions against `target serve`
0.3.1, a release build, on `real-catalog`: 166 hubs, the first 40 targets by fan-in, fan-out, blast radius, exposure
and betweenness. "Whole" is the route without the limit of the tool: 500 for a dossier and a neighbourhood, the same page for the targets.

| Call | Largest, whole | Largest, given | Lowest limit applied | Lowered by the budget | Withheld |
|---|---:|---:|---:|---:|---:|
| `get-coverage` | 681,331 | 18,504 | 5 of 10 | 1 of 1 | 0 |
| `get-coverage`, `listLimit` 100 | 681,331 | 22,411 | 6 of 100 | 1 of 1 | 0 |
| `list-targets`, 10 rows, 5 orders | 54,929 | 12,702 | 10 of 10 | 0 of 5 | 0 |
| `list-targets`, 25 rows, 5 orders | 113,529 | 28,190 | 25 of 25 | 0 of 5 | 0 |
| `get-dossier` | 211,134 | 29,192 | 2 of 10 | 8 of 166 | 0 |
| `get-dossier`, `listLimit` 100 | 211,134 | 29,891 | 3 of 100 | 85 of 166 | 0 |
| `get-neighbourhood`, depth 1 and 3, `both` and `dependents` | 126,776 | 27,254 | 100 of 100 | 0 of 664 | 0 |

Every value of the coverages and of the dossiers was at its place in the whole document.

**The four others (run, 2026-12-31, tasks 3.1 and 3.2),** the same way and on the same hubs, with the
directory `fixtures/directories/stored`. "Whole" is the answer of the route.

| Call | Largest, whole | Largest, given | Lowest limit applied | Lowered by the budget | Withheld |
|---|---:|---:|---:|---:|---:|
| `simulate-removal`, one entity | 97,239 | 6,960 | 10 of 10 | 0 of 166 | 0 |
| `simulate-removal`, one entity, `listLimit` 100 | 97,239 | 19,824 | 100 of 100 | 0 of 166 | 0 |
| `simulate-removal`, 50 entities | 253,869 | 22,710 | 10 of 10 | 0 of 1 | 0 |
| `simulate-removal`, 50 entities, `listLimit` 100 | 253,869 | 27,723 | 12 of 100 | 1 of 1 | 0 |
| `list-proposals`, two stored, one unread | 4,099 | 4,183 | 10 of 10 | 0 of 1 | 0 |
| `get-proposal`, one stored | 5,991 | 5,991 | none | | 0 |
| `get-proposal`, a draft or a refusal | 5,692 | 5,692 | none | | 0 of 166 |
| `list-results`, two results | 3,549 | 3,633 | 10 of 10 | 0 of 1 | 0 |

Every value was at its place in the whole document.

A stored proposal can hold 262,144 bytes: the independent review stored a valid one that was answered in 87,700.
A dossier cuts most of its lists itself and puts the exact count beside them, but returns
`surfaces.apis` and `surfaces.resources` whole: three hubs of 166 stay over 30,000 at `listLimit=1`.

In a dossier, 23,197 characters are one question whose `parts` and `ids` repeat its `text`. In a page of
targets, `facets` take 12,637. A neighbourhood is at most 269 characters an element, so 100 elements fit.

`q` of `targets` finds no System. No question of §1 needs that: rows carry `system`, `domain` and
`owner`, and the catalog plugin registers `query-catalog-entities` for looking up an entity.

## Answer

Option 1 of the brief holds: no MCP code in TARGET. Two assumptions of the brief do not: a static token
is outside the permission policy, and the plugin cannot name the agent behind one. The permission
closes the tools and not the graph: the proxy answers every signed-in user, and every token whose
restrictions do not leave it out. What was measured
fits the budget by dropping and cutting, except the neighbourhood, which needs one parameter on its
route, and a large stored proposal, which is withheld.

## Confidence

High on what was run: one copy to the model, and 29,883 characters whole. Medium on the limits of Claude
Code: they are read in its documentation, and none was reached. 2.26 characters a token is one answer,
with one model; text with more prose and fewer ids has more characters a token.

## Effect on the design

- §5.4: "a principal without the permission is refused" holds for users. For a static token the
  grant is its restriction to `target` ([ADR 0032](../decisions/0032-agent-authorization.md)). Refusing a
  caller that is not a user can be built: it would stop the token restricted for agents, and leave the
  token without restrictions its proxy.
- An instance that does not want agents to read stored proposals leaves the three actions out by
  configuration: nothing to build.
- §5.5: a parameter `limit` on the neighbourhood route ([ADR 0033](../decisions/0033-agent-actions-and-answers.md)).
  `list-results` names no snapshot, because its route depends on none.
- §5.7: no cancellation at the pin, a timeout only. The principal is in the audit events of the MCP backend.
