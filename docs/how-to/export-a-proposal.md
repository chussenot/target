---
title: Export a proposal and hand over the package
description: From a label to a Litmus package somebody else applies, by drafting a proposal, supplying what the catalog does not hold, validating, exporting and handing over.
audience: users
status: active
updated: 2026-12-30
---

# Export a proposal and hand over the package

Turn one labelled target into a set of files that a person can apply and start on a cluster.

**TARGET applies nothing and starts nothing.** It opens no connection to a cluster, records no
approval, and does not know which cluster a package is applied to: `kind-test` below is a name you
write, compared as text. The run, and the agreement of whoever owns the workload, are outside the
tool.

## Before you start

- The `target` binary on your path: [Install and build](install-and-build.md).
- A snapshot. The steps use the fixture `workload-hints` and run from the root of the repository.
  With your own catalog, skip step 1 and take a target from `target targets`.
- The four facts no catalog holds, from whoever runs the workload: the environment, the kind of
  the workload, the service account the experiment runs as, and a URL that answers without a token
  from a pod of the namespace.

## Steps

1. Ingest the catalog:

   ```sh
   target ingest --from-file fixtures/backstage/workload-hints/entities.yaml --data-dir ./target-data
   ```

2. Draft the proposal and keep it in a file:

   ```sh
   target proposal draft component:default/hub-selector --data-dir ./target-data > hub-selector.yaml
   ```

   The ref carries its kind: `hub-selector` alone is not found. When the file starts with
   `outcome: refusal`, there is no draft for that target and `explanation` says why.

3. List what is left for you:

   ```sh
   target proposal validate hub-selector.yaml
   ```

   ```text
   valid, incomplete
   id:     tgt-hub-selector-97126965a5
   digest: cc21870c9371b331243b490433961446ab481f30f98e22fc211199ccf1e33ab2

   To complete it, 4 reasons:
     - `workload.environment` is `missing`: a person must supply it
     - `workload.kind` is `missing`: a person must supply it
     - `workload.serviceAccount` is `missing`: a person must supply it
     - `validation.probes[0].url` is `missing`: a person must supply it

   TARGET records no approval: `safety.approvalRequired` is a declaration for whoever runs the experiment.
   ```

4. Open `hub-selector.yaml` in an editor and write the three facts of the workload:

   ```yaml
   workload:
     environment: kind-test
     namespace: shop
     kind: deployment
     selector: app=hub-selector
     serviceAccount: litmus-runner
   ```

   `namespace` and `selector` were there, copied from annotations of the catalog. Check them against
   the cluster: they are as old as the first ingest of the snapshot.

5. Write the URL of the probe, after its `method`. `pathCandidates`, at the end of the file, lists
   the paths the catalog declares; nothing says that one of them is a health check:

   ```yaml
       method: GET
       url: http://hub-selector.shop.svc.cluster.local:8080/health
   ```

6. Allow the environment in the proposal, by the same name:

   ```yaml
     allowedEnvironments:
     - kind-test
   ```

7. In `resolution`, turn `source: missing` into `source: supplied` for the four facts:
   `workload.environment`, `workload.kind`, `workload.serviceAccount` and
   `validation.probes[0].url`. Leave the two `declared` entries as they are. If you corrected a
   `declared` value in step 4, turn its entry into `supplied` too.

8. Read the rest of the file: the duration, the timings of the probe, the abort conditions and the
   constraints are defaults. Then validate again:

   ```sh
   target proposal validate hub-selector.yaml
   ```

   The first line is `valid, complete`. The digest follows from the content, so yours differs as
   soon as one value does.

9. Export it, and allow the environment a second time, as the person who exports:

   ```sh
   target proposal export hub-selector.yaml --to litmus --allow-environment kind-test --output hub-selector-package
   ```

   ```text
   package: hub-selector-package
   engine:  tgt-hub-selector-97126965a5-6e4866b517c9, stopped

   TARGET applied and started nothing. The README.md of the package says what applying does, and how to start and stop.
   ```

## Hand it over

Give two things to the person who runs experiments on that cluster, someone with rights in the
namespace of the workload:

- the directory `hub-selector-package`, whole. Its `README.md` is written for them: what a run can
  delete, what the cluster must already have, and the commands that apply, start, stop and export
  the result;
- `hub-selector.yaml`, the proposal the package was made from.

Then:

- Send the proposal to the owner of the workload as well, and get their agreement before the start.
  No file of the package says that anybody agreed, and Litmus 3.33.0 does not ask the workload.
- Say in words which cluster `kind-test` is.
- Keep `hub-selector.yaml` as you exported it, under review with your other files. The engine is
  named after its digest: once the file changes, the package belongs to another version.
- Ask for the two files the README exports after the run, the ChaosResult and the ChaosEngine:
  [Attach the result of a run](attach-a-result.md) makes a result file beside the proposal from them.

## Check it worked

The package holds four files:

```sh
find hub-selector-package -type f | sort
```

```text
hub-selector-package/README.md
hub-selector-package/manifests/chaosengine.yaml
hub-selector-package/manifests/chaosexperiment-pod-delete.yaml
hub-selector-package/package.json
```

The experiment in it is stopped:

```sh
grep engineState hub-selector-package/manifests/chaosengine.yaml
```

```text
  engineState: stop
```

## What commonly goes wrong

A refused export writes nothing, and its message starts with a reason id.

| Message | Do |
|---|---|
| `is not an entity of the snapshot` | Write the kind in the ref: `component:default/hub-selector` |
| `incomplete` | Supply each field it names, and set its entry in `resolution` to `supplied` |
| `incomplete`, about `safety.allowedEnvironments` | Add the name of `workload.environment` to that list |
| `environment-not-allowed` | Give `--allow-environment` the name the proposal holds, or set `TARGET_ALLOWED_ENVIRONMENTS` |
| `unsupported-parameter` | The export takes a `deployment`, a selector of one `key=value`, and a namespace Kubernetes accepts |
| `is not empty` | Name a new directory: a package never replaces another |

Every reason id: [Command line](../reference/cli.md#target-proposal-export). The fields and the four
sources: [Experiment proposals](../reference/experiment-proposals.md). What a draft does and does
not say:
[How to read what TARGET says](../explanation/reading-the-output.md#a-draft-of-an-experiment-proposal).
