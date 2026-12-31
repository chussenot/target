---
title: Take the experiment gate
description: For the operator, the steps from a labelled target to the attached result of the first run on a cluster of their own, who agrees to what, the decisions to take, and what to record.
audience: users, maintainers
status: active
updated: 2026-12-31
---

# Take the experiment gate

The one step of the experiment proposals that needs you, a cluster of yours and the owner of a workload
(bead `tgt-xp-6.6`). Until it is taken, the Litmus package is "exported, run once on kind; not yet run by
the operator".

**One package, one non-production cluster, one run.** The gate asks whether the path holds outside the
kind clusters of this repository. A run that reads `contradicts` or `inconclusive` takes the gate as
well as one that reads `supports`: what counts is that it is recorded as it was.

## Before you start

- The `target` binary on your path ([Install and build](install-and-build.md)), and a snapshot of your
  catalog ([Take the data gate](take-the-data-gate.md)).
- A git repository of yours for the proposals. The record of the gate is in this repository, which is
  public: names of your workloads, namespaces and clusters stay out of it.
- A cluster that is not production, and a workload there that you can lose for a minute.

Who agrees to what. TARGET records none of it:

| Who | Agrees to | Where it shows |
|---|---|---|
| The owner of the workload | its pods being deleted, on that cluster, at that time | their review of the proposal |
| The owner of the namespace | Litmus acting there, and an account that can delete any of its pods | what they apply: [Prepare a namespace for an experiment](prepare-a-namespace-for-an-experiment.md) |
| You, who export | the environment, by its name on the allow-list | `--allow-environment` |
| The person who runs the package | the cluster, the moment, and the number of ready pods | the start, which is theirs alone |

**The allow-list.** Gate 3 kept it to `kind-test` until this gate
([decision 6](../explanation/reviews/gate-3.md#outcome)). From this gate on it holds the real name of the
non-production environment, and never one of production. It is a name compared as text: it binds the package
to no cluster ([risks](../explanation/risks.md), R52).

## Steps

1. Choose a target: one that carries "Potential SPOF", whose workload is a Deployment with at least two
   pods, and that answers a `GET` without credentials:

   ```sh
   target targets --label potential-spof
   ```

   Prefer one whose owner is at hand over the first of the list.
2. Draft, complete and store the proposal, and have the owner of the workload review it:
   [Complete a draft and store it](complete-a-draft-and-store-it.md). Write the real name of the
   environment in `workload.environment` and in `safety.allowedEnvironments`. Leave `attempts` at 1.
3. Have the namespace prepared, and the probe URL tested from a pod:
   [Prepare a namespace for an experiment](prepare-a-namespace-for-an-experiment.md).
4. Export with that same name, and hand over the package:
   [Export a proposal and hand over the package](export-a-proposal.md).

   ```sh
   target proposal export proposals/my-target.yaml --to litmus --allow-environment <your environment> --output my-target-package
   ```

5. The person who runs it follows the `README.md` of the package from top to bottom: the count of the
   pods, the start, the log followed to a file while the run goes on, the export, the clean-up. Ask them to
   note what the README did not tell them.
6. Attach the two files they send back, and read the log if a probe failed:
   [Attach the result of a run](attach-a-result.md).

   ```sh
   target result attach proposals/my-target.yaml --from chaosresult.yaml --engine chaosengine-after.yaml
   target proposal status proposals
   ```

   Compare the line `Litmus selected:` with the name of the Deployment you agreed on with its owner, and with
   the pods counted before the start: TARGET knows the selector only, and compares nothing. If the result says
   that the experiment ended with an error, the run says nothing about the workload: read the code in the
   result and the reason in `chaosresult.yaml`.

   The dossier and the label are what they were: [Two kinds of evidence](../explanation/two-kinds-of-evidence.md).
7. Take the two decisions below, write the record, then change the texts.

## The decisions waiting

| Decision | Recommendation | Price of the other choice |
|---|---|---|
| Whether an origin under `fan-in-hub` or `transit-point` reads `changed` when only its rank or the population of the catalog moved ([R60](../explanation/risks.md)) | Keep showing the difference, and do not let it alone turn the origin to `changed`. This changes the comparison of [ADR 0021](../explanation/decisions/0021-lifecycle-computed-id-and-digest.md) and is not built | Left as built, these origins read `changed` at almost every snapshot of a living catalog, and nobody reads them |
| One attempt for each check, the default of a draft ([ADR 0027](../explanation/decisions/0027-http-probes-get-only.md#amendment-one-attempt-a-check)) | Already agreed. Say whether your run gives a reason to reopen it: one lost request reads `contradicts` | More attempts hide a short outage |

Say also whether the gate opens other environments than the one you used.

## Write the record

Create `docs/explanation/reviews/experiment-gate.md` from this template, once the run is done and not
before. Keep what you did not do as not done:

```markdown
---
title: Experiment gate
description: The first run of a package on a cluster of the operator, its reading, the decisions taken, and what the run did not check.
audience: maintainers
status: approved
updated: <the day>
---

# Experiment gate

**Outcome (<the day>): <continue, change something first, or stop>.** One package was run once on a
non-production cluster of the operator. The reading was `<supports, contradicts or inconclusive>`. This
closes bead `tgt-xp-6.6`.

The organisation, the workload and the cluster are not named: this page is public.

## What was run

| | |
|---|---|
| Label of the target, tool version | |
| Kubernetes and Litmus versions, how Litmus was installed | |
| Ready pods counted before the start | |
| Fault and probe: duration, interval, attempts | |
| Verdict and reading | |
| Workload Litmus says it selected: the one agreed on, or not (do not write its name) | |
| Error of the run, its code only | |
| Log: failure before or after the first deletion, when a probe failed | |
| Clean-up: what was left | |

## Who agreed

<the owner of the workload, the owner of the namespace: by role, and to what>

## What the guides and the README did not say

<each point where somebody had to ask or guess>

## Decisions

| Decision | Taken |
|---|---|
| Rank and population in an origin (R60) | |
| One attempt for each check (ADR 0027) | |
| Environments on the allow-list from now on | |

## Not checked by this run

<another environment, another load, a second run, a GitOps controller, a StatefulSet>
```

It needs its entry in `mkdocs.yml` and in the table of
[Gate reviews](../explanation/reviews/index.md): [Write documentation](write-documentation.md).

## Change the texts

Only after the record, and with what the run showed, no more: one run, in one environment.

| File | Replace |
|---|---|
| `README.md`, "What it is not" | "exported, run once on kind; not yet run by the operator" |
| `CLAUDE.md`, the rule that ends with "until task 6.6 closes" and the same sentence | the whole rule |
| `docs/explanation/architecture.md`, §1 | the same sentence |
| `docs/reference/harness.md`, "Full run of a package" | the same sentence |
| `docs/reference/status.md` | the same sentence, "Still asked of the operator", the row of Phase 4 and "Not run, by anyone" |
| `docs/explanation/brief.md`, §2 | it does not hold the sentence: add to the dated note on the amendment what was run |
| `docs/explanation/risks.md` | R35, R48, R52, R60 to R63: what the run showed of each |
| This page | its first section: the gate is taken |

The [packet of Gate 3](../explanation/reviews/gate-3.md) and the
[confirmations](../explanation/studies/litmus-confirmations.md) are records of their day: leave them.
`git grep "not yet run by the operator"` finds a text that was missed.

Then run `mise run check-docs` and `mise run docs-build`, and close the bead:
[Work a bead](work-a-bead.md).
