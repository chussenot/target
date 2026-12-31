---
title: Tools for agents review
description: The independent review of the change "agent-tools", each finding with its resolution and commit, the points of the change brief, and what the reviewer did not check.
audience: maintainers
status: active
updated: 2026-12-31
---

# Tools for agents review

**Date:** 2026-12-31. **Bead:** `tgt-mcp-4.4`. **Tree reviewed:** `d345709`.

**Outcome: no blocker.** Two major and seven minor findings, all resolved. The reviewer read the
resolutions on `d32a0a5` and found four more minor points, resolved too. **Nobody has read the resolutions of those four.**

## Scope

One reviewer, who had written none of the code, looked at the backend plugin, its ten tools and their pages. The
reviewer called the tools through a standard MCP client on `real-catalog`, put a hostile service in the place of
`target serve`, and broke the code one line at a time to see which tests went red.

## Findings

| Finding | Resolution | Commit |
|---|---|---|
| **M1, major.** Seven of the nine tools that take `snapshot` could stop sending it to the service with every test green | One test loops over the registered tools. `mcp-test` calls the nine with the older id after a refresh | `a67e7db`, `f24b8b8` |
| **M2, major.** A component of an excluded type, 88 of `real-catalog`, was refused by `get-dossier`, `get-proposal` and `find-path`, while the text of the first two accepted any component | The parameters say that it is refused, how to know the types, and which two tools take it; `find-path` also says that it refuses a System. The error names the cause when the service gives it, in words fixed in the plugin | `4105779` |
| m1, minor. Halving a limit could ask the service seven times, 35 seconds each, after the MCP client had given up at 60 | 50 seconds for a call in all; each request keeps its 35. Past it, the error asks for a smaller limit | `4105779` |
| m2, minor. Over about 2,000 unread files, `list-proposals` gave as exact a total the service had shortened, and dropped the entry that says so | Past 1,000 unread files, `atLeast` in place of `total`, and that last entry is kept | `cddec57` |
| m3, minor. `transitive` holds the direct dependents in a dossier and leaves them out in a removal; neither description said so | One sentence in each | `63d8654`, `4105779` |
| m4, minor. Fifty long edge ids are over the 16 KiB the service reads of a request; the caller was told of an outage | The error asks for fewer values | `4105779` |
| m5, minor. A document without a snapshot passed as an answer | Refused on every route but that of the results | `4105779` |
| m6, minor. `snapshot.catalogUrl`, the address of the catalog, is in every answer that names a snapshot, and no page said so | Stated in [the how-to](../../how-to/connect-an-agent.md), [the reference](../../reference/agent-tools.md) and [R70](../risks.md). The field stays | `6ba2b46`, `4105779` |
| m7, minor. Four changes left every test green: the direction of a failure reversed in two descriptions, the sentence on the blast radius shortened, `surfaces.resources` not cut | A test for each | `a67e7db` |

The reviewer also noted a comment that gave the test application a policy that allows everyone. Its permissions are
off. Corrected in the test and in [the harness](../../reference/harness.md) (`f24b8b8`).

### Second pass

The reviewer ran the probes and the broken lines again: eight findings resolved, m2 in part. New, all minor:

| Finding | Resolution |
|---|---|
| N1. The delta spec, the architecture and `CLAUDE.md` still promised an exact total for every list | The exception is in the spec, with a scenario, and in the two others |
| N2. No test held the bound of 1,000 unread files | The test runs at 1,001 as well |
| N3. No test held the 35 seconds of a request once a call has its deadline | A test with both |
| N4. This page left out the reserve of the reviewer on point 2 | Added below |

An answer is accepted when `snapshot.id` is any text: the reviewer judged that enough for a service the operator configures.

## The points of the change brief

[Change brief](../brief-mcp.md) §11, as the reviewer judged them on `d345709`, before the resolutions:

| Point | Verdict |
|---|---|
| 1. A standard client discovers ten tools, and no MCP endpoint is TARGET's own | met |
| 2. Each question of §1 is answered by the workflow | met on fixtures. M2 was the gap for libraries |
| 3. Every answer names its snapshot, fits the budget or says it was cut, and equals its route | met, except m2 and m5 |
| 4. No call succeeds without credentials or without the permission | met. A denied user was seen only with a mocked policy |
| 5. No analysis outside the Rust service | met |
| 6. The frontend plugin behaves as before | met |
| 7. The documentation holds a client configuration that was run | met in part: the run of Claude Code rests on [the study](../studies/actions-registry-and-mcp.md) |
| 8. OpenSpec, Beads and the status agree | met |

## Not checked by the reviewer

- Claude Code itself, and the sign-in of a user over MCP.
- Of the how-to: `exclude`, the permission settings, copying the package into another repository, the undo steps.
- A user denied by a real permission policy.
- The Rust test suites, and `mise run docs-build`.

The resolutions were run against `mise run backstage`, `mcp-test` and `e2e`; none was run on another instance.
