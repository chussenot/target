---
title: Complete a draft and store it
description: From a draft, printed by the command or copied from the plugin, to a complete and validated proposal in a file under review.
audience: users
status: active
updated: 2027-01-01
---

# Complete a draft and store it

Turn a draft into a proposal file that holds every fact, in a directory whose changes are reviewed.

**The review and the merge of that file are the approval.** TARGET records none, and no page of the
plugin saves or changes a proposal: you complete it in an editor.

## Before you start

Two questions, to whoever runs the workload. An answer can make the experiment useless, and nothing is written yet:

- **How many pods serve it?** One: its deletion interrupts the service until the pod is replaced. Add a pod first.
- **Which of its dependents tolerate its absence?** None: a run that passes changes little, since each of them still requires the target.

Then have:

- The `target` binary on your path: [Install and build](install-and-build.md).
- A git repository that keeps the proposals in one directory, `proposals` below. The proposal names a
  namespace, a selector, in-cluster addresses and a service account: choose who can read it.
- The four facts no catalog holds, from whoever runs the workload: the environment, the kind of
  the workload, the service account the experiment runs as, and a URL that answers without a token
  from a pod of the namespace.

The steps use the fixture `workload-hints` of this repository. To follow them, ingest it from the root
of the repository; with a catalog of your own, take a target from `target targets`:

```sh
target ingest --from-file fixtures/backstage/workload-hints/entities.yaml --data-dir ./target-data
```

## Steps

1. Put the draft in a file of the directory, in one of two ways. They give the same bytes for the same
   snapshot and configuration.

   With the command:

   ```sh
   mkdir -p proposals
   target proposal draft component:default/hub-selector --data-dir ./target-data > proposals/hub-selector.yaml
   ```

   The ref carries its kind: `hub-selector` alone is not found. When the file starts with
   `outcome: refusal`, there is no draft for that target and `explanation` says why.

   From the plugin: open the target in the Targets view, go down to **Experiments**, choose **Show the
   YAML**, then **Copy the YAML**, and paste it in `proposals/hub-selector.yaml`.

   One question has one id, so a target already stored for the same label is the same proposal: change
   its file, and do not store a second one. Two files with one id are both set aside.

2. List what is left for you:

   ```sh
   target proposal validate proposals/hub-selector.yaml
   ```

   ```text
   valid, incomplete
   id:     tgt-hub-selector-97126965a5
   digest: 771cfda9bd1f0f0c050b5c1b02b551d1dd5b25174b8c03ddce51443abcb251db

   To complete it, 4 reasons:
     - `workload.environment` is `missing`: a person must supply it
     - `workload.kind` is `missing`: a person must supply it
     - `workload.serviceAccount` is `missing`: a person must supply it
     - `validation.probes[0].url` is `missing`: a person must supply it

   TARGET records no approval: `safety.approvalRequired` is a declaration for whoever runs the experiment.
   ```

3. Open the file in an editor and write the three facts of the workload:

   ```yaml
   workload:
     environment: kind-test
     namespace: shop
     kind: deployment
     selector: app=hub-selector
     serviceAccount: litmus-runner
   ```

   `namespace` and `selector` were there, copied from annotations of the catalog, and are as old as the
   first ingest of the snapshot. Check them against the cluster: this must list the pods of one workload,
   and at least two.

   ```sh
   kubectl --namespace shop get pods --selector app=hub-selector
   ```

4. Write the URL of the probe, after its `method`. `pathCandidates`, at the end of the file, lists
   the paths the catalog declares; nothing says that one of them is a health check:

   ```yaml
       method: GET
       url: http://hub-selector.shop.svc.cluster.local:8080/health
   ```

5. Allow the environment in the proposal, by the same name, in place of the empty list:

   ```yaml
     allowedEnvironments:
     - kind-test
   ```

6. In `resolution`, turn `source: missing` into `source: supplied` for the four facts:
   `workload.environment`, `workload.kind`, `workload.serviceAccount` and
   `validation.probes[0].url`. Leave the two `declared` entries as they are. If you corrected a
   `declared` value in step 3, turn its entry into `supplied` too.

   An entry that is `inferred` holds a `suggestion`, which is a guess and no value: check it, write the
   value in its field, and set the entry to `supplied`.

7. Read the rest of the file: the duration, the timings of the probe, the abort conditions and the
   constraints are defaults. A check of the probe is one attempt, so one request that gets no answer
   during the run is enough to read `contradicts`. Then validate again:

   ```sh
   target proposal validate proposals/hub-selector.yaml
   ```

   The first line is `valid, complete`. The digest follows from the content, so yours differs as
   soon as one value does.

8. Propose the change, as you do for any file of that repository:

   ```sh
   git switch --create propose-hub-selector
   git add proposals/hub-selector.yaml
   git commit --message "Propose an experiment on hub-selector"
   ```

   Push the branch and open a merge request. Ask the owner of the workload to review it: what they accept
   is the namespace and the selector, whose pods are deleted, the environment, and the abort conditions.

## Check it worked

Ask where each stored proposal stands:

```sh
target proposal status proposals --data-dir ./target-data
```

The table has one row for each:

```text
File               Target                          Label           Completeness  Origin   Results
-----------------  ------------------------------  --------------  ------------  -------  -------
hub-selector.yaml  component:default/hub-selector  Potential SPOF  complete      current  none
```

Then:

- [Export it and hand over the package](export-a-proposal.md), from the file as it was merged;
- [Bring the proposals directory to the service](bring-a-proposals-directory-to-the-service.md), for the
  API to give it to others.

## What commonly goes wrong

| Message | Do |
|---|---|
| `is not an entity of the snapshot` | Write the kind in the ref: `component:default/hub-selector` |
| `has a value while its entry in resolution is missing` | Set that entry to `supplied` |
| ``is `missing`: a person must supply it``, or `inferred` | Write the value of the field, and set its entry to `supplied` |
| `which is not in safety.allowedEnvironments` | Add the name of `workload.environment` to that list |
| `Several files have one id`, in the status | Keep one of the files it names |

The fields, the bounds and the four sources:
[Experiment proposals](../reference/experiment-proposals.md). What a draft does and does not say:
[How to read what TARGET says](../explanation/reading-the-output.md#a-draft-of-an-experiment-proposal).
Why a proposal is a file: [ADR 0020](../explanation/decisions/0020-proposals-are-files.md).
