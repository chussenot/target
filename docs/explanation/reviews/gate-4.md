---
title: Gate 4
description: The decisions for the operator, departures from the change brief, open risks, the independent review, the gap of the service and what will not be built, for the change "agent-tools" after its Phases 1 to 3.
audience: maintainers
status: proposed
updated: 2026-12-31
---

# Gate 4

The design gate of [tools for agents through MCP](../brief-mcp.md). **Not answered.** No production code was
written. Evidence: [the study](../studies/actions-registry-and-mcp.md). Design: [architecture §13](../architecture.md#13-tools-for-agents-proposed),
ADRs [0029](../decisions/0029-agent-backend-plugin.md) to [0033](../decisions/0033-agent-actions-and-answers.md), the
OpenSpec change `agent-tools`, 15 tasks as beads `tgt-mcp-*`.

## 1. Decisions

Ranked by what they cost to get wrong.

| # | Question | Recommendation | The other choice |
|---|---|---|---|
| 1 | A static token is never checked against the permission policy: a policy that denies everyone still lets it read the whole graph. Accept it? | **Accept**, with the restriction to `mcp-actions` and `target` as the grant, and recommend sign-in for production ([ADR 0032](../decisions/0032-agent-authorization.md)) | Refuse service principals: every caller is a named user, no agent runs without a browser sign-in |
| 2 | Before the plugin is installed on your instance: does it hold static tokens without restrictions? Each would read the whole graph | **Check `backend.auth.externalAccess` first.** Only you can see it | None |
| 3 | Agents read stored proposals: namespaces, selectors, in-cluster addresses, service account names. Extend [ADR 0008](../decisions/0008-service-token-visibility.md) to agents? | **Accept**, as for signed-in users. The answers go to whatever model the agent uses | Leave out `list-proposals`, `get-proposal` and `list-results`: questions 9 and 10 have no answer |
| 4 | The gap: add `limit`, 1 to 500, default 500, to `graph/neighborhood`? | **Approve.** One parameter; an answer without it keeps its bytes | A neighbourhood over budget is withheld: question 3 has no answer for hubs |
| 5 | The budget is 30,000 characters, for 10,000 tokens, counted on one of the two copies Backstage sends | **Accept as provisional.** Task 1.4 reads what Claude Code counts | Wait for a measurement before any code |
| 6 | An answer that cannot be cut and is over the budget is withheld, with its size and where to read it. Expected for a large stored proposal | **Accept**: half a proposal is worse than none | Send it whole and let the client truncate it |
| 7 | Approve ADRs 0029 to 0033, and the amendment of ADR 0003? | **Approve** | Say which |

## 2. Departures from the change brief

| Brief | Here | Why |
|---|---|---|
| §0, start after `experiment-proposals` is archived | Started while its task 6.6 is open | Your decision of 2026-12-31. Two changes are open at once |
| §5.4 and §7, a principal without the permission is refused | True of users only | The pinned version never asks the policy about a service |
| §5.4, a static token restricted to what it needs | By plugin, not by permission name | A token restricted by permission name gets no tool over MCP |
| §5.7, cancellation passed on | A timeout only | The registry gives an action no signal |
| §5.7, each call is logged with the principal | Calls that reach a tool; the subject of a static token is only in the audit of the MCP backend | The registry refuses before the plugin runs, and hides the subject |
| §7, every error says refine, wait or stop | Except the refusal for want of the permission: "not found" | It is worded by the registry |
| §11 point 3, every answer names its snapshot | Except `list-results` | Its route depends on none |
| Appendix A, the registry does not enforce permissions | It does, for the visibility permission | Run at the pin. The plugin checks again, in case that changes |

## 3. The gaps

| Question | Closest route | Smallest change | Cost |
|---|---|---|---|
| 3, for a hub | `graph/neighborhood`, 126,210 characters | `limit`, already a constant of the service | One parameter, its tests, the OpenAPI document and two generated files: task 2.1 |
| 3, every name of the 673 direct dependents of a hub | `dossier` and `whatif` hold them | None proposed: the count is exact, the names are cut | A paged list of dependents, if an agent needs it |
| Finding a System, a Domain or a Group by name | `targets` finds targets only | None: no question of §1 needs it, and the catalog plugin has an action for it | |

## 4. Open risks

R64 to R71 in the [risk register](../risks.md). The three to weigh: a static token outside the policy (R65), an agent
that repeats a cut answer as a whole one (R68), catalog text that reaches a model (R69).

## 5. Independent review

By an agent with fresh context, on commit `417e6ca`. No blocker, six major, eight minor. It reproduced the authorization
measurements. **It has not seen the resolutions.**

| # | Finding | Resolution |
|---|---|---|
| M1 | The cut reported false totals for a dossier: 20 for 93 | Resolved: only a list that comes whole is cut by the plugin; a test on this case |
| M2 | A path was cut at 10 | Resolved: never cut; a scenario at distance 14 |
| M3 | Cutting rows broke the paging of targets | Resolved: rows are never cut, the route is asked for fewer |
| M4 | A stored proposal can exceed the budget; four actions had no measure | Resolved: withheld with its size (decision 6). `get-snapshot`, `find-path` and `list-proposals` measured; `list-results` not |
| M5 | The plugin cannot log a call the registry refused | Resolved: requirement narrowed |
| M6 | No task checked a denied user on all ten tools | Resolved: task 4.1 |
| m1 | Tokens without restrictions gain access at installation | Resolved: R65, decision 2, the how-to of task 4.3 |
| m2, m3 | No plan if the gap is refused; an older service ignores `limit` | Resolved: ADR 0033, task 2.1, R71 |
| m4 | The generated types of the frontend change | Resolved: said in the proposal and task 2.1 |
| m5, m6 | Fixtures that did not fit two scenarios | Resolved: the design names them |
| m7, m8 | The check of §2 not reported; "not found" for a denied user | Resolved: the study; section 2 above |

While resolving M1, a wider sample, 166 hubs in place of 28, showed three dossiers over budget at the smallest `listLimit`.
The rule covers them.

## 6. What will not be built

An MCP server of TARGET's own; resources and prompts; any write; the Litmus package; validation of a proposal the agent
supplies; betweenness recomputed in a what-if; the diff and the overview; filtering by entity; a shared package of types;
a cache; a retry.

## 7. Verified, not verified

Verified by running: discovery and calls by a standard MCP client; five configurations of authorization; the errors;
the sizes above; `mise run check`; `mise run docs-build`; `mise run openspec-check`; the only ready bead of the change is this gate.

Not verified: Claude Code connected to anything, its count of an answer, a dot in a tool name; the sign-in of an MCP
client; the plugin in the workspace of this repository, since the spike ran outside it with npm; the Backstage version of
your instance and whether it runs the MCP Actions backend.
