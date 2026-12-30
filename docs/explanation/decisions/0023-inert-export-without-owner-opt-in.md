---
title: "ADR 0023: The export is inert and explicit, and claims no opt-in of the workload owner, because Litmus 3 has none"
description: "Overturns one item of change brief §5.6: annotationCheck does not exist in Litmus 3.x. Confirms the rest, and says what protection is left."
audience: contributors
status: proposed
updated: 2026-12-30
---

# ADR 0023: The export is inert and explicit, and claims no opt-in of the workload owner, because Litmus 3 has none

## Context

[Change brief](../brief-experiment-proposals.md) §5.6 lists what makes an export safe to
hand over. One item carries the owner's consent: "`annotationCheck: "true"`, so the workload
owner's opt-in annotation is required."

Evidence, from two studies that each ran it on Litmus 3.33.0:
[Litmus operator mode](../studies/litmus-operator-mode.md) and
[Litmus pod deletion semantics](../studies/litmus-pod-delete-semantics.md).

- **`annotationCheck` does not exist.** The field and every use of the `litmuschaos.io/chaos`
  annotation left the operator at 3.0.0. The CRD keeps unknown fields under `.spec`, so
  `annotationCheck: "true"` is accepted, stored, ignored, and dropped at the operator's first
  update. A workload without the annotation had a pod deleted, in both studies.
- **`engineState: stop` is inert** (ran). An engine created stopped gets no status, no
  finalizer, no pod and no event. A merge patch to `active` starts it; a patch to `stop`
  aborts it. Omitted, the field means `active`.
- **`appinfo.applabel` unites its parts** (read): each comma-separated part is a selector of
  its own. `labelMatchMode: intersection` is in the Go types and refused by one of the three
  CRD files ([ADR 0022](0022-operator-mode-litmus-3-33.md)). An `appinfo` with only `appns`
  targets any pod of the namespace; `applabel` without `appkind` makes the operator stop the
  engine.
- **Defaults differ** between the installed ChaosExperiment and the code: `FORCE` is `"true"`
  in the first and false in the second, the duration 15 and 30. `TARGET_PODS` overrides the
  selector. `NODE_LABEL` lists nodes, a cluster-scoped read. Every `env` value is a string;
  an integer is refused (ran).
- A probe with `stopOnFailure: true` in mode `SOT` that fails stops the experiment before
  anything is deleted (ran).
- A probe URL goes through Go `text/template`.
- The fault's published permissions are eleven rules, all namespaced. A narrower set passed
  one run on a Deployment; that is one run.

Unknown: the behaviour under a GitOps controller. Read, not run: selection rules, ranges,
`serial`, the `Error` verdict.

## Decision

**Overturn the `annotationCheck` item. Confirm the others.** TARGET never emits
`annotationCheck`, and nothing it writes says or implies that the owner of the workload
agreed. The README of every package says: *Litmus 3.33.0 has no opt-in of the workload: any
pod the selector matches, in a namespace where the service account may delete pods, can be
deleted.*

What an export is made of:

| Rule | How |
|---|---|
| Inert when applied | `engineState: stop`, always written. The README gives the patch that starts it and the patch that stops it |
| One namespace, three coordinates | `appns`, `applabel` and `appkind` are all written; the adapter's type has no optional one. `appkind` is `deployment`, `statefulset` or `daemonset`; only `deployment` was run |
| The selector is not widened | exactly one equality requirement, `key=value`. A selector with several requirements or a set-based form is refused as an unsupported parameter. `labelMatchMode` is never written |
| Every tunable written, as quoted strings | `TOTAL_CHAOS_DURATION`, `CHAOS_INTERVAL`, `FORCE`, `PODS_AFFECTED_PERC`, `SEQUENCE`, `RAMP_TIME`, `RANDOMNESS: "false"`, `POD_TERMINATION_ORDER`, `DEFAULT_HEALTH_CHECK: "true"`, and `statusCheckTimeouts`, `jobCleanUpPolicy` on the engine. Ranges and `SEQUENCE: random` are refused |
| Never written | `TARGET_PODS`, `NODE_LABEL`, `annotationCheck`, any header, secret or token |
| Precondition | the first probe is `SOT` with `stopOnFailure: true` on the hypothesis URL ([ADR 0027](0027-http-probes-get-only.md)): a target that does not answer before the fault is not touched |
| Environment | the environment of the proposal must be in the proposal's own allowed list **and** in the allow-list of whoever exports (`--allow-environment`, `TARGET_ALLOWED_ENVIRONMENTS`), empty by default |
| Service account | referenced by a supplied name. The package holds no ServiceAccount, Role or RoleBinding, and lists the eleven published rules as "what Litmus documents" |
| Namespaced only | a ChaosEngine and a ChaosExperiment, in one namespace |
| Traceable | labels `target.internal/proposal-id`, `proposal-digest` (12 characters), `tool-version`, `litmus-version`; annotations for the whole digest, the entity refs and the snapshot id |
| All or nothing | a refusal writes no file; a package is written to a temporary directory and renamed |

**What is left in place of the opt-in, weakest first.**

1. `engineState: stop`. It guards against applying by accident, not against a person who
   starts the engine.
2. The two allow-lists. They guard against a mistaken name. Whoever runs
   `target proposal export` sets the flag, and a name cannot tell that `prd-eu` is
   production. The service's list is the operator's.
3. The precondition probe. It guards an unhealthy target, not an unwilling owner.
4. The single-requirement selector. It keeps Litmus from deleting more than Backstage lists.
5. **The service account.** It is the one control a cluster enforces: nothing is deleted
   unless someone with rights on the namespace created an account allowed to delete pods
   there, and the engine names it. It is consent for a namespace, not for a workload.

This is weaker than the brief assumed. No control here belongs to the owner of the targeted
workload unless that owner also owns the namespace. **It is a decision for the gate**: accept
this residual, or require more before anything is exported.

**Not known to TARGET, and said in the README:** how many replicas the workload has. With
one, "one pod" is every pod. A proposal may carry "at least two replicas" as a constraint;
it is a declaration for the executor and nothing checks it.

**GitOps, unverified.** A controller that reverts drift would turn a manual `active` back to
`stop`, and a patch to `stop` aborts a run. The README says so, and says that under GitOps
the start is a commit.

## Alternatives

| Option | Price |
|---|---|
| Never emit `annotationCheck`, state the absence, keep the remaining controls (chosen) | The safety property "the owner opted in" is gone and replaced by "someone with rights on the namespace provided an account". Selectors Backstage accepts are refused. The README carries three warnings a person can skip |
| Emit `annotationCheck: "true"` as the brief says | One line. The manifest would claim a control that 3.33.0 does not have, and a reviewer who knows Litmus 2 would believe it |
| TARGET's own annotation on the workload, checked by a second precondition | An owner-level opt-in again. Checking it needs a Kubernetes probe that reads the workload, so more permissions for the account and a second probe type; TARGET never annotates a workload, so the owner would follow a convention only TARGET knows. Not run |
| Ship a Role and a RoleBinding narrowed to the selector | Kubernetes RBAC cannot restrict `delete pods` by label, and TARGET would create a permission, which ADR 0017 excludes |
| Write `labelMatchMode: intersection` for multi-requirement selectors | More declared selectors exportable. Where the installed CRD lacks the field it is refused under strict validation and pruned silently otherwise, and the selector then becomes a union: more pods than declared. Never run |
| `engineState: active`, "applying is starting" | One step less for the executor. The package is no longer inert |
| No export until Litmus has an owner opt-in | No residual. The feature stops at the proposal |

## Consequences

- Brief §5.6 loses its second item; acceptance point 5, "is inert", now means `engineState:
  stop` and nothing about consent.
- The plugin shows the absence of an opt-in beside the Litmus preview, in the same words as
  the README.
- The adapter's manifest types are closed: a field outside them cannot be emitted, which is
  the only guard where the CRD accepts anything.
- The exact strings of `POD_TERMINATION_ORDER`, and `experimentImage` on the engine, were
  read and not run: the export slice confirms them on kind before the golden files are fixed.
- The contract's "duration" and "interval" bound rounds, not a number of deletions: a round
  selects again and waits for the pods to come back.
- New risks: [R35, R37, R47, R48](../risks.md).
