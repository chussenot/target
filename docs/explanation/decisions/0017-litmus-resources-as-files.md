---
title: "ADR 0017: TARGET may generate Litmus resources as files, and nothing more"
description: "Reverses one item of the exclusions of brief §2; the rest of the list stands."
audience: contributors
status: approved
updated: 2026-12-31
---

# ADR 0017: TARGET may generate Litmus resources as files, and nothing more

## Context

[Brief §2](../brief.md#2-boundaries) excludes permanently "failure injection,
experiment orchestration, infrastructure modification, and any integration with Toxiproxy,
Chaos Mesh or LitmusChaos", and states that describing what could be probed and computing
hypothetical removals "is the whole of its relationship with chaos engineering". The README
repeats it as a fact.

[The change brief](../brief-experiment-proposals.md) asks for a bridge from a label to a
practical check: a reviewable experiment proposal, and Litmus resources rendered from it,
executed by someone else, somewhere else (§1, §2.1). That contradicts one item of the
exclusion, on intent. The change brief §2 says which wins.

## Decision

Exactly one item of the exclusion is reversed.

| Brief §2 item | After this ADR |
|---|---|
| Any integration with LitmusChaos | **TARGET may generate Litmus resources as files.** No other form of integration: no client of a Litmus or Kubernetes API, no ChaosCenter call, no dependency on a Litmus library |
| Failure injection | Unchanged: excluded |
| Experiment orchestration (start, schedule, stop, approve) | Unchanged: excluded |
| Infrastructure modification, including any Kubernetes permission | Unchanged: excluded |
| Toxiproxy, Chaos Mesh | Unchanged: excluded |
| Datadog in every form | Unchanged: excluded, and no Datadog probe in an export |

The sentence of brief §2 becomes: TARGET may describe what could be probed, may compute
hypothetical removals mathematically, may draft and validate an experiment proposal, may
render Litmus resources from it as files, and may attach a result produced elsewhere. That
is the whole of its relationship with chaos engineering.

What "as files" means, so the boundary can be tested:

- The product writes files to a directory the caller names, or returns them in a `GET`
  response. It opens no connection to a cluster and holds no kubeconfig.
- Nothing the product offers applies, starts, schedules or stops anything, in the command
  line, the service or the plugin.
- The test harness may install Litmus on the kind cluster it creates and deletes, and run a
  package there (change brief §11). The harness is not the product.

When each text changes:

| Text | Changes when | Why |
|---|---|---|
| Brief §2 | Gate 3 approves: done on 2026-12-30 | it states intent |
| README, `CLAUDE.md`, the boundaries in [architecture](../architecture.md) | the capability ships: the README and the architecture done on 2026-12-31, `CLAUDE.md` still to change | they state facts |

## Alternatives

| Option | Price |
|---|---|
| Generate Litmus resources as files, nothing else (chosen) | A permanent exclusion is reopened, so every later request ("just add an apply button") has a precedent to cite; the boundary must be held by tests and by the dependency rule, not by the absence of code. A generated manifest can be wrong in ways only a run shows |
| Keep the exclusion; stop at the dossier | Nothing to build or hold. The unknowns `runtime-redundancy` and `dependency-criticality` that every dossier states stay unanswerable from inside the tool, and each team rewrites the same manifest by hand, without the origin, the sources of the fields or the safety defaults |
| A neutral experiment description, with Litmus as one of several exports | An abstraction over one implementation: the fault model would be shaped by guesses about platforms nobody asked for. Brief §2 already refuses an adapter layer before a second source exists; the same reasoning applies |
| Integrate with ChaosCenter or apply through the Kubernetes API | TARGET becomes an execution platform: credentials, permissions, identity of the caller, audit. Reverses ADR 0003 and most of brief §2 |

## Consequences

- The exclusion list of brief §2 was rewritten at Gate 3, on 2026-12-30, item by item as in
  the table above.
- A crate boundary carries the rule: the Litmus adapter depends on the proposal contract
  alone, and `mise run check` verifies it (change brief §5.1).
- No dependency on a Kubernetes or Litmus client library enters the workspace. A check
  refuses one.
- The wording rules gain one: an outcome **supports** or **contradicts** a hypothesis, and
  never proves one. "Potential SPOF" stays "Potential" whatever the outcome.
- The decisions that follow from this one (where proposals live, the lifecycle, the Litmus
  mode, the inert export, workload hints, results) are separate ADRs, 0018 onwards.
