---
title: From a label to an attached result
description: Follow one Potential SPOF from its label to a draft, a complete proposal, a stopped package and the result of a recorded run, with files only and no cluster.
audience: users
status: active
updated: 2026-12-31
---

# From a label to an attached result

A dossier ends with what the catalog cannot tell. At the end of this lesson you will have taken one
such question through every step TARGET has for it: a draft, a complete proposal, a package for
Litmus, and the result of a run beside the proposal.

It takes about ten minutes. You need no cluster and no Litmus.

**Nothing runs in this lesson.** TARGET never runs an experiment. The result you will attach was
recorded on 2026-12-30, on a test cluster of this project, and its names were edited to fit the
proposal of this lesson. It says nothing about a system of yours.

## Before you start

Do [Your first analysis](01-your-first-analysis.md) first. In a terminal at the root of the
repository, set the path as you did there:

```sh
export PATH="$(cargo metadata --format-version 1 | jq -r .target_directory)/release:$PATH"
target --version
```

```text
target 0.3.1
```

## 1. Gather the files

Make a directory for this lesson, copy four files of the fixtures into it, and go there:

```sh
mkdir "$HOME/target-experiment"
cp fixtures/backstage/workload-hints/entities.yaml "$HOME/target-experiment/catalog.yaml"
cp fixtures/proposals/complete.yaml "$HOME/target-experiment/completed.yaml"
cp fixtures/litmus/pass.yaml "$HOME/target-experiment/chaosresult.yaml"
cp fixtures/litmus/engine-complete.yaml "$HOME/target-experiment/chaosengine.yaml"
cd "$HOME/target-experiment"
ls
```

```text
catalog.yaml
chaosengine.yaml
chaosresult.yaml
completed.yaml
```

The first is a catalog. You will meet the three others one at a time.

## 2. Find the label

Ingest the catalog into a data directory of this lesson, and list its Potential SPOFs:

```sh
export TARGET_DATA_DIR=data
target ingest --from-file catalog.yaml
target targets --label potential-spof
```

```text
snapshot 77088249016ecb04c45d46e0b2cc0088dfe6e6beb04b67ddce24fc822b525491
[...]
  - component:default/hub-selector, Potential SPOF: blast radius 6, upper bound over declared dependencies, at least the floor of 5; the transitive dependents span 2 declared systems (system:default/mobile, system:default/web) and 2 declared owners (group:default/team-mobile, group:default/team-web)
[...]
```

`hub-selector` is the first of the list. Write its dossier to a file, and read what it does not know:

```sh
target dossier component:default/hub-selector --format md > before.md
grep 'Runtime' before.md
```

```text
- Runtime redundancy of the target: the catalog cannot show whether it is replicated in production.
```

That is the question of this lesson. Keep `before.md`: you will compare it at the end.

## 3. Ask for a draft

```sh
mkdir proposals
target proposal draft component:default/hub-selector > proposals/hub-selector.yaml
grep 'expectedBehaviour' proposals/hub-selector.yaml
```

```text
  expectedBehaviour: The probe on `component:default/hub-selector` answers 200 from before the first deletion until the pods are running again.
```

The draft turns the label into a hypothesis: the component keeps answering while one of its pods is
deleted. Look at where each fact about the workload comes from:

```sh
grep -E '^- field|^  source' proposals/hub-selector.yaml
```

```text
- field: workload.environment
  source: missing
- field: workload.namespace
  source: declared
- field: workload.kind
  source: missing
- field: workload.selector
  source: declared
- field: workload.serviceAccount
  source: missing
- field: validation.probes[0].url
  source: missing
```

Two facts are `declared`: they are annotations of the catalog. Four are `missing`, and TARGET does not
guess them.

## 4. See the export refuse it

Try to export the draft as it is:

```sh
target proposal export proposals/hub-selector.yaml --to litmus --allow-environment kind-test --output package
```

```text
error: proposal export failed, no package was written: incomplete: the proposal is incomplete: `workload.environment` is `missing`: a person must supply it; `workload.kind` is `missing`: a person must supply it; `workload.serviceAccount` is `missing`: a person must supply it; `validation.probes[0].url` is `missing`: a person must supply it
```

No package was written. A person who knows the workload has to supply the four facts.

## 5. Take the completed proposal

For this lesson somebody did: `completed.yaml` asks the same question with the four facts written in.
The recorded run belongs to that exact file, so put it in the place of your draft:

```sh
cp completed.yaml proposals/hub-selector.yaml
target proposal validate proposals/hub-selector.yaml
```

```text
valid, complete
id:     tgt-hub-selector-97126965a5
digest: 8d8cabb09eefe596ea97b1949207c0f76e3d0096e6ef1c5bae63047a8ce9373c

TARGET records no approval: `safety.approvalRequired` is a declaration for whoever runs the experiment.
```

See what the person supplied:

```sh
grep -A5 '^workload:' proposals/hub-selector.yaml
```

```text
workload:
  environment: kind-test
  namespace: shop
  kind: deployment
  selector: app=hub-selector
  serviceAccount: litmus-runner
```

`completed.yaml` was written by hand and not from your draft, so it differs in more than the four facts:

- **`attempts` is 3, where your draft says 1.** A check then passes if one of three attempts does. The run you
  attach in this lesson was made with 3, which hides more short outages than a draft of today.
- `safety.allowedEnvironments` names `kind-test`, without which the export is refused, and four entries of
  `resolution` moved from `missing` to `supplied`.
- The title, the description and the sentences of the hypothesis, of the abort conditions and of the
  preconditions are worded differently.
- The two `snapshotId` are an example, and name no snapshot of yours.

## 6. Export the package

```sh
target proposal export proposals/hub-selector.yaml --to litmus --allow-environment kind-test --output package
```

```text
package: package
engine:  tgt-hub-selector-97126965a5-8d8cabb09eef, stopped

TARGET applied and started nothing. The README.md of the package says what applying does, and how to start and stop.
```

The name of the engine is the id of the proposal and the first 12 characters of its digest. Check that
the experiment is stopped:

```sh
grep 'engineState' package/manifests/chaosengine.yaml
```

```text
  engineState: stop
```

Outside a lesson, you would now hand the package to somebody with rights on a cluster, who would agree
with the owner of the workload, count its pods, start the experiment and export two files.

## 7. Open the recorded result

`chaosresult.yaml` stands for the first of those files. It was recorded, as said at the top of this
page: you did not cause it. See which engine it names, and what Litmus concluded:

```sh
grep -E '^  engine:|verdict: Pass$' chaosresult.yaml
```

```text
  engine: tgt-hub-selector-97126965a5-8d8cabb09eef
    verdict: Pass
```

The engine is the one of your package. That name is how TARGET knows which proposal a run belongs to.

## 8. Attach it

`chaosengine.yaml` is the second file. It holds the time of the run:

```sh
target result attach proposals/hub-selector.yaml --from chaosresult.yaml --engine chaosengine.yaml
```

```text
attached: proposals/tgt-hub-selector-97126965a5.671b43f20c31.result.yaml
reading: supports
Litmus selected: deployment hub-selector
time of the run: 2026-12-30T21:45:22Z, from the ChaosEngine

The outcome supports the hypothesis. It was observed once, in one environment.
Every probe passed, from before the first deletion to the end of the run.
A person has to check that the workloads Litmus says it selected are the one of the proposal: its selector gives no name to compare with.
The file does not show how many pods served the target, nor a check that was missed or passed at a later attempt: one pod replaced in time gives the same result.
A result changes no label, no rank and no dossier.
```

The reading is `supports`: the component kept answering, that once. The line about the pods matters:
the run does not say that a second pod was there.

## 9. See where the proposal stands

```sh
target proposal status proposals
```

```text
[...]
File               Target                          Label           Completeness  Origin   Results
-----------------  ------------------------------  --------------  ------------  -------  --------
hub-selector.yaml  component:default/hub-selector  Potential SPOF  complete      current  supports
[...]
```

The label is still "Potential SPOF". Write the dossier again and compare it with the first one:

```sh
target dossier component:default/hub-selector --format md > after.md
cmp before.md after.md && echo "the dossier did not change"
```

```text
the dossier did not change
```

The dossier says what the catalog declares. The result says what was observed in one run. They stay two
documents.

## 10. Remove the files

```sh
cd
rm -r "$HOME/target-experiment"
unset TARGET_DATA_DIR
```

## What you have

- the path of one question: label, draft, complete proposal, package, result;
- the two moments that belong to people and not to TARGET: supplying the facts, and running the
  experiment;
- a result read with its limits, beside a label it did not change.

## Where to go next

- [Two kinds of evidence](../explanation/two-kinds-of-evidence.md): why a result never changes a label,
  and what each reading means.
- [Complete a draft and store it](../how-to/complete-a-draft-and-store-it.md),
  [Export a proposal and hand over the package](../how-to/export-a-proposal.md) and
  [Attach the result of a run](../how-to/attach-a-result.md): the same steps on a target of your own.
- [Experiment proposals](../reference/experiment-proposals.md): the document, field by field.
