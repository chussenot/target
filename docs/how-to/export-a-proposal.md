---
title: Export a proposal and hand over the package
description: From a complete proposal to a Litmus package somebody else applies, by validating, exporting and handing over.
audience: users
status: active
updated: 2026-12-31
---

# Export a proposal and hand over the package

Turn a complete proposal into a set of files that a person can apply and start on a cluster. **If all you
have is a draft**, begin with [Complete a draft and store it](complete-a-draft-and-store-it.md): a draft
is never exported.

**TARGET applies nothing and starts nothing.** It opens no connection to a cluster, records no
approval, and does not know which cluster a package is applied to: `kind-test` below is a name you
write, compared as text. The run, and the agreement of whoever owns the workload, are outside the
tool.

## Before you start

- The `target` binary on your path: [Install and build](install-and-build.md).
- The complete proposal, as it was merged. The export reads that file and nothing else: no snapshot and
  no data directory.

The steps run from the root of the repository, on a proposal of the fixtures. With a proposal of your
own, skip step 1.

## Steps

1. Take a complete proposal:

   ```sh
   mkdir -p proposals
   cp fixtures/proposals/complete.yaml proposals/hub-selector.yaml
   ```

2. Check that nothing is left for you:

   ```sh
   target proposal validate proposals/hub-selector.yaml
   ```

   The first line is `valid, complete`. Otherwise the reasons say what to
   [complete](complete-a-draft-and-store-it.md#steps).

3. Export it, and allow the environment by the name the proposal holds. The proposal allowed it once; this
   is the second time, by the person who exports:

   ```sh
   target proposal export proposals/hub-selector.yaml --to litmus --allow-environment kind-test --output hub-selector-package
   ```

   ```text
   package: hub-selector-package
   engine:  tgt-hub-selector-97126965a5-8d8cabb09eef, stopped

   TARGET applied and started nothing. The README.md of the package says what applying does, and how to start and stop.
   ```

## Hand it over

Give two things to the person who runs experiments on that cluster, someone with rights in the
namespace of the workload:

- the directory `hub-selector-package`, whole. Its `README.md` is written for them: what a run can
  delete, what the cluster must already have, and the commands that apply, start, follow, stop, export
  the result and clean up;
- `proposals/hub-selector.yaml`, the proposal the package was made from.

Then:

- Send the proposal to the owner of the workload as well, and get their agreement before the start.
  No file of the package says that anybody agreed, and Litmus 3.33.0 does not ask the workload.
- Ask them to count the pods right before the start, on that cluster. The README gives the command, for
  this package:

  ```sh
  kubectl get pods -n shop -l app=hub-selector
  ```

  With fewer than two ready, do not start: the run would test the restart of one pod, and its result
  could read `supports` all the same. TARGET counts nothing, and no file shows it afterwards.
- Say in words which cluster `kind-test` is.
- Leave the proposal as you exported it until the run is over. The engine is named after its digest: once
  the file changes, the package belongs to another version.
- Send whoever owns the namespace to [Prepare a namespace for an experiment](prepare-a-namespace-for-an-experiment.md):
  the package carries no account and no permission, and TARGET creates none.
- Ask for the two files the README exports after the run, the ChaosResult and the ChaosEngine, and for
  `experiment.log`, the log it has written during the run. Afterwards the log may be gone from the cluster:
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
| `incomplete` | Supply each field it names, and set its entry in `resolution` to `supplied` |
| `incomplete`, about `safety.allowedEnvironments` | Add the name of `workload.environment` to that list |
| `environment-not-allowed` | Give `--allow-environment` the name the proposal holds, or set `TARGET_ALLOWED_ENVIRONMENTS` |
| `unsupported-parameter` | The export takes a `deployment`, a selector of one `key=value`, and a namespace Kubernetes accepts |
| `is not empty` | Name a new directory: a package never replaces another |

Every reason id: [Command line](../reference/cli.md#target-proposal-export). The fields and the four
sources: [Experiment proposals](../reference/experiment-proposals.md).
