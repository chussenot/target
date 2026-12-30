---
title: Litmus operator mode
description: Research for the experiment-proposals change, questions 1, 2, 8 and 9. The Litmus version to pin, how strict its CRDs are, what a ChaosEngine needs without ChaosCenter, the permissions of pod deletion, and what ChaosCenter would change.
audience: contributors
status: complete
updated: 2026-12-30
---

# Litmus operator mode

## Question

[Change brief](../brief-experiment-proposals.md) §13, questions 1, 2, 8 and 9. Which Litmus 3.x to pin, where its CRDs are published and how strict they are? What does a ChaosEngine need without ChaosCenter, and does the package carry the pod-delete ChaosExperiment? Which namespaced permissions does pod deletion need? What would ChaosCenter change?

## Method

Tags listed with `git ls-remote`; five repositories fetched at the pinned tag and read. Manifests downloaded and inspected with `spikes/litmus-operator-mode/crd_strictness.py`. Then a kind 0.33.0 cluster (Kubernetes 1.37.0) of its own, deleted afterwards: the CRDs applied, the 13 files of `spikes/litmus-operator-mode/cases/` sent with `kubectl apply --dry-run=server`, and two real pod-delete runs with the other files of the spike directory.

**Ran** means executed here. **Read** means source or documentation at the tag, not executed.

What was kept of the runs is in `spikes/litmus-operator-mode/samples/`: for run 1, the ChaosResult, the engine after the run and the logs of the runner and of the experiment (`run1-*`); for run 2, the engine as applied, with `annotationCheck: "true"`, and the ChaosResult (`run2-*`). **Ran, output not kept** marks what was executed and left no file: the output of the 13 server-side dry runs, the operator log of the engine that waited for a ChaosExperiment, and, for run 2, the experiment log and the engine after the run. Task 3.3 of the change runs these again and keeps the output.

Not verifiable here: `github.com` release pages and the GitHub API are blocked in this session, so "latest stable" rests on tags, images and published files, not on the "Latest" badge. No HTTP probe was run (question 6 is another study). ChaosCenter was not installed.

## Evidence

### Versions (ran: `git ls-remote`, `docker manifest inspect`, `curl`)

| Repository | Tag | Commit | Note |
|---|---|---|---|
| `litmuschaos/litmus` | `3.33.0` | `c367faf`, tagged 2026-10-15 | highest tag; `3.32.0` is 2026-09-17 |
| `litmuschaos/chaos-operator` | `3.33.0` | `01a76ca`, 2025-11-18 | tags `3.24.0` to `3.34.0` all name this commit |
| `litmuschaos/chaos-runner` | `3.33.0` | `173b5ff`, 2025-04-02 | no `3.34.0` |
| `litmuschaos/litmus-go` | `3.33.0` | `fd7e7a5`, 2026-10-14 | `3.34.0` names the same commit |
| `litmuschaos/chaos-charts` | `3.33.0` | `ce7338e`, 2026-10-27 | no `3.32.0`, no `3.34.0` |

`3.34.0` exists only as a tag on two component repositories and as two images. It has no `litmus` tag, no `chaos-runner` image, no chart tag and no operator manifest (404). It is not a release.

Images, digest of the multi-platform index as pulled: `litmuschaos/chaos-operator:3.33.0` `sha256:e65d0dd6af5e…`, `chaos-runner:3.33.0` `sha256:58d6a64021e2…`, `go-runner:3.33.0` `sha256:45175ec4e505…` (448 MB in the node). The manifests name them through `litmuschaos.docker.scarf.sh/litmuschaos/`, a download-counting redirect.

### Files inspected

| File | URL | sha256 |
|---|---|---|
| Operator, RBAC and the three CRDs | <https://litmuschaos.github.io/litmus/litmus-operator-v3.33.0.yaml> | `0e91c8b555d92ae04464813dd65f7aac2df279731670116f9a67678616a5a8d4` |
| CRDs of the operator repository | `raw.githubusercontent.com/litmuschaos/chaos-operator/3.33.0/deploy/chaos_crds.yaml` | `b78460035ed3ae759a5b0234c151881f8e5153aa6a06738448ee28dc3ec8002a` |
| CRDs of ChaosCenter | `raw.githubusercontent.com/litmuschaos/litmus/3.33.0/mkdocs/docs/3.33.0/litmus-portal-crds.yml` | `68a59d93b7a488cd9fb686c304f14be147cce037ef7ca5e65605063d76b02fee` |
| pod-delete ChaosExperiment | `raw.githubusercontent.com/litmuschaos/chaos-charts/3.33.0/faults/kubernetes/pod-delete/fault.yaml`, byte-identical to `hub.litmuschaos.io/api/chaos/3.33.0?file=faults/kubernetes/pod-delete/fault.yaml` | `f9c236981d17c1ad90a15031e9021b0748fa2b8f97697074eaed4e725f0a54f0` |

The first file is not in the `litmus` tree at tag `3.33.0` (the tree stops at `litmus-operator-v3.31.0.yaml`). It is on `master` and on GitHub Pages, so it is addressable by URL and hash, not by tag.

The three CRD sources disagree on ChaosEngine. The Pages file has `runProperties.initialDelaySeconds` and `labelMatchMode` and no `sloProbe`. The other two have `sloProbe` and `evaluationTimeout` and lack those. ChaosCenter's copy also allows `appkind: job`. ChaosExperiment and ChaosResult are identical in all three.

### CRD strictness (ran again with [its output](litmus-confirmations.md#the-api-server))

All three kinds: `litmuschaos.io/v1alpha1`, one version, `Namespaced`, CRD API `apiextensions.k8s.io/v1`, no status subresource.

| Kind | `x-kubernetes-preserve-unknown-fields` at | Constraints |
|---|---|---|
| ChaosEngine | `.spec`, `.spec.components.runner`, `.spec.experiments[].spec.components`, `.status` (and `sidecar[]` on Pages) | 11 patterns, among them `engineState` `^(active\|stop)$`, `appkind`, probe `type` and `mode`; `required` only in nested objects (selectors, probes, env sources); nothing required at `.spec` |
| ChaosExperiment | `.spec.definition`, `.status` | `scope` `^(Namespaced\|Cluster)$` |
| ChaosResult | `.spec`, `.status` | none: any content is valid |

Server-side dry run of the cases, with `--validate=strict` then `--validate=ignore`. The 13 manifests are in `spikes/litmus-operator-mode/cases/`; the answers were not kept then, and are the same in the run of [Litmus confirmations](litmus-confirmations.md#the-api-server):

| Case | Strict | Ignore |
|---|---|---|
| Unknown field directly under `.spec` (`annotationCheck`, `notAField`) | accepted, stored | accepted, stored |
| Unknown field under `experiments[].spec.components` | accepted | accepted |
| Unknown field under `appinfo`, a probe, or `runProperties` | rejected | accepted, pruned silently |
| `engineState: paused`, `appkind: Deployment`, probe `mode: Sometimes` | rejected | rejected |
| Env `value: 30` or `responseCode: 200` unquoted; probe without `url` | rejected | rejected |
| Engine with no `engineState`, service account or experiment, or no `spec` at all | accepted | accepted |
| ChaosResult with arbitrary content | accepted | accepted |

### Operator mode (ran; see what was kept under Method)

Everything in one namespace, no ClusterRole or ClusterRoleBinding in the cluster: the CRDs, `chaos-operator` with `WATCH_NAMESPACE` set to its namespace and a Role (`operator-namespaced.yaml`, the shape of ChaosCenter's own `manifests/namespace/2b_litmus_deployment.yaml`), a two-replica workload, the chaos service account.

- Engine created with `engineState: stop`: no pod, empty status.
- Patched to `active` without a ChaosExperiment: no runner; the operator logs `ChaosExperiment.litmuschaos.io "pod-delete" not found` and retries. When the ChaosExperiment was applied, the waiting engine started by itself (output not kept; [ran again](litmus-confirmations.md#the-engine)).
- Run 1, Role copied from the fault's `spec.definition.permissions`: one of two pods deleted, verdict `Pass` (`samples/run1-experiment.log`, `run1-chaosresult.yaml`). Runner pod and experiment job both ran as `chaosServiceAccount` (`run1-runner.log`).
- Run 2, reduced Role below and `annotationCheck: "true"` on a workload without the annotation (`samples/run2-engine-applied.yaml`; the committed `engine.yaml` is that of run 1 and has no such field): `Pass`, the second passed run of the same ChaosResult (`run2-chaosresult.yaml`). A pod deleted, and the field stored and without effect: ran, output not kept; the other study kept the same observation in `spikes/litmus-semantics/samples/run.log`. `grep -ri annotationcheck` finds no code in `chaos-operator`, `chaos-runner` or `litmus-go` at the tag, only one comment and the documentation.

Read: the runner image comes from the operator's `CHAOS_RUNNER_IMAGE`, else `litmuschaos/chaos-runner:latest`. The fault image, command, defaults and `imagePullPolicy: Always` come from the ChaosExperiment. An engine can override the image with `experimentImage`, not the pull policy. The chart default of `FORCE` is `"true"`.

### Permissions of pod deletion

The fault's `permissions`, the "Minimal RBAC" of the documentation and `chaos-operator/tests/manifest/pod_delete_rbac.yaml` are the same eleven rules (ran: compared by script). No per-fault `rbac.yaml` exists in `chaos-charts` 3.33.0.

| API group | Resources | Published verbs | Enough in run 2 |
|---|---|---|---|
| core | `pods` | create, delete, get, list, patch, update, deletecollection | get, list, delete |
| core | `pods/log` | get, list, watch | get |
| core | `events` | create, get, list, patch, update | create, get, patch, update |
| core | `configmaps` | get, list | none |
| core | `pods/exec` | get, list, create | none |
| core | `replicationcontrollers` | get, list | none |
| `apps` | `deployments`, `statefulsets`, `replicasets`, `daemonsets` | list, get | `deployments`, `replicasets` |
| `apps.openshift.io`, `argoproj.io` | `deploymentconfigs`, `rollouts` | list, get | none |
| `batch` | `jobs` | create, list, get, delete, deletecollection | create, get, list, delete |
| `litmuschaos.io` | `chaosengines`, `chaosexperiments`, `chaosresults` | create, list, get, patch, update, delete | engines: get, patch, update; experiments: get; results: create, get, list, patch, update |

## Answer

**Question 1. Pin 3.33.0.** One API version, `litmuschaos.io/v1alpha1`. Vendor the CRDs from the Pages URL above, by sha256. The schemas are half strict: types, patterns and probe requirements are enforced; the top of `.spec` and `components` accept anything; ChaosResult accepts anything.

**Question 2. Operator mode needs** the three CRDs (cluster-scoped objects), one `chaos-operator` watching the namespace, a `pod-delete` ChaosExperiment **in the engine's namespace**, the chaos service account, and the three images. The ChaosExperiment is required: without it nothing runs.

**Question 8. A Role is enough.** The eleven published rules; eight narrower ones passed one run. A ClusterRole is needed only for what sits outside the namespace: installing the CRDs, the operator when installed cluster-wide from the published manifest, and `NODE_LABEL`, which lists nodes (read). An application in another namespace needs a Role there (read, not run).

## ChaosCenter mode (read, not built)

| Aspect | Operator mode | ChaosCenter 3.33.0 |
|---|---|---|
| Unit applied | ChaosEngine | Argo `Workflow` (or `CronWorkflow`) stored in ChaosCenter, sent to the cluster by its subscriber |
| ChaosExperiment | applied beforehand | an `install-chaos-faults` step runs `kubectl apply` from `litmuschaos/k8s:latest` |
| Engine | a manifest | an artifact inside the `run-chaos` step, with `generateName` and `{{workflow.parameters…}}` templates |
| Probes | inline | objects of a project in ChaosCenter's database. On save, an engine without a `probeRef` annotation gets one probe created per inline probe and the annotation written; an engine with no probe is refused (`chaos_experiment/ops/service.go:413`). At run time the reference is expanded back into the engine (`probe/handler/handler.go:729`) |
| In the cluster | operator | plus workflow-controller, subscriber, event-tracker, chaos-exporter, and the Argo CRDs |
| Identities | one supplied account | `argo-chaos` for the workflow, `litmus-admin` for chaos, both installed with the infrastructure |
| Outside the cluster | nothing | the ChaosCenter servers and their database, a registered infrastructure and a project (from the architecture, not read at the tag) |
| Result | ChaosResult | ChaosResult plus the run record in ChaosCenter |

A ChaosCenter package would not be self-contained: the probe objects, the project and the infrastructure id live in ChaosCenter, and saving an experiment writes to it. Upload of an engine with inline probes exists, so an operator-mode engine is a reasonable input to that path later. Nothing here was run.

## Confidence

High on versions, hashes, strictness and the two runs: executed, on one cluster, once each; the strictness table, the waiting engine and part of run 2 have no kept output. Medium on the reduced Role: one run, a Deployment, `jobCleanUpPolicy: delete`, no probe, no abort. Medium on "3.33.0 is the latest release": inferred from tags and artifacts. Low on ChaosCenter details beyond the lines cited.

## Effect on the design

**§5.5 stands, with one correction.** An engine is not self-contained. The package should **carry** the ChaosExperiment as its own file, the upstream `fault.yaml` vendored unmodified and identified by its sha256 in the package manifest. Reasons: it is required, it is namespaced and inert alone, and it pins the fault image and command. The README must say two things: applying it replaces a `pod-delete` ChaosExperiment already in that namespace, and applying it while an `active` engine waits starts that engine. Also set `experimentImage` in the engine (read, not run).

**Offline CRD validation is worth keeping and proves half.** It catches wrong types, unquoted strings, bad enumerations and malformed probes, provided the validator rejects unknown fields where the schema is closed. It cannot catch a misspelt or obsolete field at the top of `.spec`. The adapter's own typed model must be the guard there, and the run on kind remains the only proof. Pin one CRD file: three exist for 3.33.0 and they differ.

**§5.6, `annotationCheck: "true"`: contradicted.** On 3.33.0 the field is accepted and ignored, so emitting it would claim an opt-in that nothing enforces. Recommendation: do not emit it, say in the README that Litmus 3.33.0 has no workload opt-in, and decide this in the ADR for §5.6. The study of question 4 should confirm.

**§5.6, permissions.** List the eleven published rules as "what Litmus documents" and no ClusterRole. Do not ship the reduced set as a claim. State the prerequisites the package does not contain: CRDs, an operator watching the namespace, the service account.

**§5.6, written tunables** matters more than assumed: the installed ChaosExperiment sets `FORCE: "true"`.

**§11, harness.** In a cloud session the node has no network and the fault uses `imagePullPolicy: Always`: the harness needs a patched ChaosExperiment and preloaded images, about 620 MB in the node.

**Appendix A** names 3.30.0; the pin is 3.33.0. Its `annotationCheck` pointer describes the documentation, not the code.

### Later faults (read only)

**Network latency** (`pod-network-latency`). Same Role rules, but a helper pod runs on the target's node with `hostPID`, `privileged`, `NET_ADMIN` and `SYS_ADMIN`, and mounts the container runtime socket. `CONTAINER_RUNTIME` and `SOCKET_PATH` describe the node, which no catalog knows. Defaults: 2000 ms for 60 s, all destinations.

**Packet loss** (`pod-network-loss`). Same mechanism and privileges. The default is 100% loss for 60 s, a partition in effect, so the percentage and `DESTINATION_IPS` or `DESTINATION_HOSTS` must be written out. This is the fault an edge label needs.

**CPU stress** (`pod-cpu-hog`). A privileged `hostPID` helper enters the target's cgroup through the runtime socket. Defaults: one core at 100% for 60 s. It says little without resource limits on the target, which the proposal would have to carry.

**Memory stress** (`pod-memory-hog`). Same helper. Default 500 MB for 60 s; above the container's limit the kernel kills it, which turns the experiment into a pod deletion with a different cause. The limit is a required input.

All four make "namespaced resources only" true of the manifests and false of the effect: the helper is privileged on a node. That belongs in the safety section before any of them is built.
