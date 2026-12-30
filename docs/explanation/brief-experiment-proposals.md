---
title: "TARGET change brief: experiment proposals and Litmus export"
description: "Source of intent for turning labels and dossiers into reviewable experiment proposals and exporting them as Litmus resources. Amends brief §2."
audience: contributors, maintainers
status: active
updated: 2026-12-30
---

# TARGET change brief: experiment proposals and Litmus export

This brief extends [the build brief](brief.md). It is committed as `docs/explanation/brief-experiment-proposals.md`. Read `CLAUDE.md`, the build brief, [the status](../reference/status.md) and this page at the start of every session.

It was written against the repository at `v0.2.0` (commit `36f978a`): Stage F, every bead closed, one binary, a `GET`-only service, a plugin with two views. Check that description first. Where the repository differs from what this page says about it, the repository is right and you note the difference. Where this page conflicts with the build brief on intent, §2 says which wins; anything else follows build brief §12.4.

This is an evolution of an existing product. The process, conventions, agents and harness of the repository apply as they are. This page says only what is new.

## 0. Operator inputs

A blank cell means "use the default". Ask only when a blank blocks you.

| Input | Value | Default when blank |
|---|---|---|
| Litmus version to target | | the latest stable 3.x at research time, pinned |
| Litmus execution mode | | operator mode: a ChaosEngine applied with kubectl or GitOps, no ChaosCenter (§5.5) |
| Litmus already installed somewhere | | no, nothing existing to match |
| Where proposals live | | files in a git repository, read by the service from a directory (§5.3) |
| Environments an export may name | | an allow-list, empty by default (§5.6) |
| API group of the contract | | decide in an ADR; not a Kubernetes API group in use |
| Run Litmus on the kind cluster of the harness | | yes, as a task outside `check` (§11) |
| Design gate (§12) | | on |

## 1. Intent

Bridge structural analysis and practical validation without making TARGET an execution platform.

```
label on a target → dossier → experiment proposal → Litmus package → execution elsewhere → result attached
```

TARGET may draft a proposal, validate it, render Litmus resources from it, package them, attach a result produced elsewhere, and show all of it.

TARGET never injects a fault, applies anything to a cluster, starts, schedules or stops an experiment, creates or changes a Kubernetes permission, approves a proposal, or offers a control that does any of these. The test harness is a separate matter (§11).

The proposal is a standalone, versioned document. It holds everything needed to produce and validate the Litmus package without the snapshot, the graph or the dossier.

**First iteration: one fault.** Pod deletion, validated by HTTP probes. Network latency, packet loss, CPU and memory stress get one paragraph each in the Litmus study, no code and no contract field. The fault model has one variant and the only export is Litmus. No multi-platform abstraction.

## 2. What this changes in the existing intent

### 2.1 The amendment

Build brief §2 and the README list integration with LitmusChaos as excluded permanently. This brief reverses exactly one part of that: **TARGET may generate Litmus resources as files.** The rest of the list stands: no failure injection, no orchestration, no infrastructure modification, no Toxiproxy, no Chaos Mesh, no Datadog (and no Datadog probe in an export).

Record it as ADR 0017. Change build brief §2 when the design gate approves, since it states intent. Change the README and `CLAUDE.md` when the capability ships, since they state facts.

### 2.2 What is preserved, and where this feature threatens it

| Existing rule | Threatened by | Resolution |
|---|---|---|
| The service answers `GET` only and the plugin never writes (ADR 0003) | "create", "approve", "attach a result" | §5.3, §5.8 |
| Same snapshot, tool version and analysis configuration give byte-identical output | creation timestamps, random identifiers, results mixed into the dossier | a draft carries no wall-clock time; identifiers are deterministic; the dossier document does not change, proposals and results are separate documents the plugin shows beside it |
| Snapshots are immutable, their `content` schema and ids unchanged (ADR 0005) | reading Kubernetes annotations | §5.7 |
| No database (ADR 0005) | lifecycle state | §5.4 |
| No score (ADR 0012) | outcomes folded into the ranking | outcomes never change a rank, a label or a dimension |
| Two views (ADR 0007) | a proposals view | §10 |
| The wording rules of the build brief | "the experiment proved it" | an outcome **supports** or **contradicts** a hypothesis. It never proves one. "Potential SPOF" stays "Potential" whatever the outcome |

Existing routes, documents and command output change by addition only.

## 3. Vocabulary

Use [the glossary](../reference/glossary.md). This feature is usually described in words that already mean something else here.

- **Finding** already means something the ingest noticed about the catalog, such as a dangling relation. It keeps that meaning. What motivates a proposal is a **label** on a **target** ([labels](../reference/labels.md)).
- There is no "finding identifier". The **origin** of a proposal is the snapshot id, the tool version, the analysis configuration, the target ref, the label id and the evidence of that label. All of them are needed: the same snapshot gives different labels under different thresholds.
- The "investigation dossier" is the **dossier**.

Add to the glossary, one meaning each: experiment proposal, origin, draft, package, result.

## 4. Things to get right

### 4.1 Two kinds of evidence

Structural evidence is declared and is an upper bound. Experimental evidence was observed once, in one environment, at one moment. They are never merged: not in the domain model, not in a document, not in the plugin. A result never removes or changes a label, and a label never implies an outcome.

### 4.2 What a pod deletion tests

Deleting pods of a target can test two different things, which map to two unknowns every dossier already states.

| Hypothesis | Dossier unknown | Fault scope | Probes observe |
|---|---|---|---|
| **Redundancy.** The target keeps answering while one of its pods is deleted | `runtime-redundancy` | one pod, or a stated share below all | the target |
| **Dependent tolerance.** The direct dependents keep answering while the target is unavailable | `dependency-criticality` | every pod, for a duration | the dependents |

The first iteration generates the redundancy hypothesis only. It is what "Potential" leaves open in "Potential SPOF", and its real blast radius is the smallest. Document dependent tolerance and do not build it. To keep it possible, each probe names the entity it observes.

### 4.3 The catalog does not know workloads

A Backstage entity is not a Kubernetes workload, and an architectural relation is never silently turned into one. Every field the export needs has one of four sources:

| Source | Means | Export |
|---|---|---|
| `declared` | read from the catalog: the Kubernetes annotations of the entity (`backstage.io/kubernetes-id`, `-namespace`, `-label-selector`), with the rule that reads them | allowed |
| `supplied` | written by a person in the proposal file | allowed |
| `inferred` | guessed by TARGET, for example from the entity name. Shown as a suggestion with its reasoning | **blocked** until a person supplies it |
| `missing` | nothing known | blocked |

The environment, the cluster, the workload kind and the in-cluster address of a probe are never in the catalog. A draft is therefore almost always incomplete, and that is the normal case, not an error.

### 4.4 Not every label gives a proposal

| Target | First iteration |
|---|---|
| Component carrying a label about being required (`potential-spof`, `fan-in-hub`, `transit-point`) | a redundancy draft |
| API with exactly one declared provider (`shared-api`) | a draft on the provider, citing the `api-provision` edge |
| Multi-provider API | none: ambiguous |
| Resource | none unless it declares workload hints: deleting a pod says nothing of a managed database |
| Edge (`transit-point` or `cluster-coupling` on an edge) | none: needs a network fault |
| `cycle-member` | none: "can any member start alone" is not a pod deletion |

Every "none" is a typed, deterministic refusal with its reason. Settle the exact table in the spec, with a fixture for each row.

### 4.5 Scale

On the generated catalog a third of the targets carry "Potential SPOF" under the default thresholds (risk R9). A draft is computed on request, for one target. No bulk generation.

### 4.6 HTTP probes

- A URL is never invented. Path candidates come only from the dossier's surfaces: `GET` operations without path parameters, of an API the observed entity provides. The address is always supplied.
- `GET` only.
- No credential. Litmus HTTP probe headers are inline, so an endpoint that needs a token cannot be probed in this iteration. The draft says so instead of emitting a header.

## 5. Decisions already made

Defaults with reasons. Research verifies them. Overturn one only with evidence, in an ADR, raised at the gate.

### 5.1 Crates enforce the boundaries

- `target-proposal`: the contract. Types, schema, validation, digest. Depends on nothing else of TARGET.
- `target-litmus`: the adapter. Depends on `target-proposal` only.
- Generation sits with the dossier code and depends on the contract.

"The adapter consumes the contract alone" then holds at compile time, and `mise run check` verifies the dependency rule. Canonical JSON lives in `target-core` today; decide how the contract shares it without depending on the graph.

### 5.2 One source for the schema

The Rust types. The JSON Schema file is generated and committed, and `check` compares it, the way it does for `openapi/target.openapi.json`. YAML and JSON are two serializations of one document. The digest is taken on canonical JSON, as for snapshots.

### 5.3 Proposals are files and the service stays read-only

1. **Files in a git repository** (default). A person creates or completes a proposal by changing a file. Review and merge of that change is the approval. `target serve` reads a proposals directory and never writes to it.
2. Service-side store with write routes. Needs to know who is calling. Today the proxy forwards no identity, so any signed-in user could approve anything. Reverses ADR 0003.
3. Database. Rejected.

Consequences to state plainly in the documentation: TARGET records no approval and cannot enforce one. How the directory reaches the container (volume, sync) is a deployment cost to price in the ADR. A service without the directory still answers drafts.

### 5.4 The lifecycle is computed, not stored

The seven proposed states conflate things with different owners. None is stored by TARGET.

| What people call a state | Known from |
|---|---|
| draft | generated on request, stored nowhere |
| incomplete, complete | validating the file |
| approved | not TARGET's: the merge, where proposals live |
| exported | not a state: export is a pure function of a complete proposal, and the package carries the id and the digest |
| executed, completed | result files naming this id and digest |
| origin current, drifted or gone | recomputing the label on the served snapshot under the current analysis configuration |

A proposal has a deterministic `id`, stable across snapshots and usable in a Kubernetes resource name, and a `digest` of its content, which is its version. A result binds to both. Regeneration never rewrites a stored proposal: it gives a draft to compare.

### 5.5 Litmus mode: operator mode first

1. **Operator mode** (default). A ChaosEngine with inline probes, as plain manifests. Self-contained, checkable against CRDs, fits GitOps.
2. ChaosCenter. The experiment is an Argo Workflow wrapping the engine, and probes are objects registered in ChaosCenter and referenced by annotation. The package then depends on state outside it. One page in the study, not built.

One mode in this iteration.

### 5.6 The export is inert and explicit

- `engineState: stop` if research confirms an engine can be created stopped and started later by a person. If it cannot, the package's README and the plugin say that applying is starting.
- `annotationCheck: "true"`, so the workload owner's opt-in annotation is required. TARGET never annotates a workload.
- Every tunable that decides what is deleted, how and for how long is written out. None is left to a default of the fault.
- The environment must be on the operator's allow-list, which is empty by default. A name cannot tell that `prd-eu` is production.
- The service account is referenced by a supplied name. The package lists the permissions it needs and contains no ServiceAccount, Role or RoleBinding.
- Namespaced resources only. Resource names are stable and derive from the id and the digest.
- Proposal id, digest, tool version and Litmus version go in labels. Entity refs and the snapshot id go in annotations, since a label value cannot hold them.
- Values the CRD types as strings are emitted as quoted strings.
- No secret, token or header.

### 5.7 Workload hints are read from `raw`

The snapshot keeps each catalog entity in `raw`, outside `content` and outside the id, as received at the first ingest of that content. Hints can therefore be older than the catalog. The proposal copies the values it used and names their source, so it stays self-contained. Promoting hints into `content` means a new schema version and new snapshot ids: only by an ADR approved at the gate.

### 5.8 Results come in by file

`target result attach` reads a ChaosResult exported by whoever ran the experiment and writes a small result file beside the proposal. No route receives a result.

## 6. The contract: `ResilienceExperimentProposal`

Serializable as YAML and JSON, with a JSON Schema. Unknown fields are rejected, as in the existing documents.

| Section | Holds |
|---|---|
| Envelope | API version, kind, id, title, description, optional owner and team |
| Origin | §3: snapshot id, tool version, analysis configuration, target ref, label id, the evidence, a pointer to the dossier |
| Hypothesis | kind (§4.2), statement, expected behaviour, the observations that would support it and those that would contradict it |
| Target | environment, namespace, workload kind, selector, and whatever else the fault needs |
| Fault | pod deletion: scope, duration, interval, graceful or forced |
| Validation | preconditions; probes (observed entity, URL, expected status, timing); success and failure criteria; recovery observation |
| Safety | approval required (a declaration for the executor), allowed environments, abort conditions, constraints, permissions required |
| Execution requirements | the capabilities the executor needs. No credential |
| Resolution | for each field the export needs: its source (§4.3) and the evidence |

Rules:

- No status field, no wall-clock time in a draft, no credential anywhere.
- Completeness is a function of the document: every field the adapter needs is `declared` or `supplied`, the environment is allowed, the fault and its parameters are supported.
- Decide in an ADR whether the source of a field sits beside its value or in the separate resolution section. The second keeps the adapter reading plain values.

## 7. Generation

Input: the dossier of one target, the `raw` entity, the analysis configuration. Output: a draft, or a refusal with its reason (§4.4).

- Reuse the dossier types. The generator does not traverse the graph or recompute a metric. If the dossier lacks something it needs, raise it at the gate.
- The hypothesis comes from the label's evidence and the dossier's unknowns, not from free text.
- Same input, byte-identical draft.

## 8. Litmus export

Input: a complete proposal, nothing else. Output: a package.

- The manifests the selected Litmus version and mode require.
- A manifest of the package: files and their hashes, proposal id and digest, tool version, Litmus version.
- A README for the person who will run it: what applying does, how to start it, how to stop it, how to export the result.

Typed refusals: incomplete, unsupported fault, unsupported parameter, environment not allowed, Litmus version mismatch. Never a partial package, and never a file written on refusal.

Generated manifests are validated offline in `check` against vendored, pinned CRD schemas, and by a server-side dry run on the kind cluster outside `check`. If the CRD schemas accept unknown fields, say so: validation then proves little, and only the run of §11 shows a package works.

## 9. Results

A result holds: proposal id and digest, the identifiers of the Litmus run, the time, the verdict as Litmus gave it, its reading (`supports`, `contradicts`, `inconclusive`), probe outcomes, the recovery observation, abort or failure information, a pointer to the original. It does not reproduce the Litmus result model.

A result for an older digest is shown as such. An aborted or errored run is `inconclusive`, never `contradicts`.

## 10. Interfaces

Sketches to settle in the design. Follow [the API conventions](architecture.md#7-api-contract) and [Change the HTTP API](../how-to/change-the-http-api.md).

```
target proposal draft <entity-ref> [--label <id>]     a draft or a refusal
target proposal validate <file>                       schema and completeness
target proposal export <file> --to litmus -o <dir>    the package or a refusal
target proposal status [<dir>]                        completeness, origin drift, results
target result attach <proposal-file> --from <file>    writes a result file
```

```
GET /api/v1/proposals            stored proposals with their computed status; filter by ref
GET /api/v1/proposal             ?id= a stored one, or ?ref=&label= a draft; format=json|yaml
GET /api/v1/proposal/package     ?id= the Litmus resources of a complete stored proposal, or a refusal
GET /api/v1/results              ?proposal=
```

**Plugin.** Start inside the dossier panel, where the engineer already is: an Experiments section for the selected target with the draft, the stored proposals, what is missing, the YAML, the Litmus preview, the download and the results. Label, proposal, package and result stay visually distinct. A list of all stored proposals is a third view and amends ADR 0007: propose it at the gate only if the section is not enough. No control writes or executes. To complete a draft, the plugin offers the YAML to copy and a link to the how-to.

## 11. Verification

Reuse the existing infrastructure and conventions. Beyond the obvious contract, generator, adapter, API and plugin tests:

- Fixtures with Kubernetes annotations, covering every row of §4.4 and every source of §4.3, with expected files.
- Golden files for drafts and packages.
- Properties: a draft is deterministic; exporting a complete proposal is deterministic; exporting an incomplete one always refuses; one `inferred` field is enough to block.
- The dependency rule of §5.1 and the schema file of §5.2, in `check`.
- The dossier and every existing document byte-identical before and after.
- On the kind cluster, outside `check`: the dry run of §8, and a full run. The harness installs the pinned Litmus, applies a package against a fixture workload, starts it, waits for the result and attaches it. The harness executes, on a cluster it created and deletes. The product still executes nothing.

Report what was run and what was not in the status page, as it is done today.

## 12. Process

Build brief §12 and §14 apply, with the agents of `.claude/agents/` and the how-to guides for ADRs, studies, gate reviews, tasks and beads.

**Phase 0. Prepare.** No production code.

- Check the description at the top of this page against the repository. One known example: the README says version 0.1.0 and the last version commit is `v0.2.0`.
- `openspec/specs/` is empty and `target-mvp` is not archived. Archive it so the new change has a baseline, and point `CLAUDE.md` at the new plan. If archiving is blocked, report it.
- Register this page in the navigation. Draft ADR 0017.

**Phase 1. Research.** Studies answering §13. Give the operator one command that counts, on a snapshot file, the labelled targets declaring workload hints. The operator runs it on the real snapshot and shares the numbers, as for the data gate.

**Phase 2. Architecture.** Update the architecture page and the risks. One ADR per decision of §5, confirming or overturning it.

**Phase 3. OpenSpec and Beads.** One change, `experiment-proposals`. Proposed capabilities, to challenge: new `experiment-proposal-contract`, `proposal-generation`, `litmus-export`, `execution-results`; modified `http-api` and `topology-visualization`. The lifecycle is not a capability, since it is computed. Every task is one bead, traces to a requirement and names its verification.

**Gate 3.** `docs/explanation/reviews/gate-3.md` as build brief §12.2 describes, plus the critical path and the list of what will not be built. Stop.

**Phase 4. Implementation**, after approval, in slices:

| Slice | Delivers |
|---|---|
| 1. Contract | types, schema, validation, digest, `proposal validate` |
| 2. Generation | drafts and refusals, `proposal draft`, the fixtures |
| 3. Litmus export | the adapter, the package, offline validation, the dry run |
| 4. Results | `result attach`, `proposal status`, origin drift |
| 5. API and plugin | the routes, the Experiments section |
| 6. Verification | the run on kind, the documentation, the independent review |

**Experiment gate.** The operator runs one exported package on a non-production cluster and attaches the result. Only the operator does this.

## 13. Research questions

Closed questions. Use the Litmus documentation and source. Harness documentation describes a fork and is not evidence.

**Litmus**

1. Latest stable 3.x, its CRD versions, where its CRD manifests are published, and how strict their schemas are.
2. What operator mode needs on that version without ChaosCenter. Is a ChaosExperiment resource for pod deletion required in the namespace, from which source and tag, and does the package carry it or reference it?
3. Can a ChaosEngine be created with `engineState: stop` and started later? What exactly happens?
4. What `annotationCheck` requires today.
5. The tunables of pod deletion and their defaults, and which of them affect safety.
6. The inline HTTP probe schema: modes, timing properties, criteria. Which mode expresses "keeps answering during the fault"?
7. The ChaosResult: verdict values, probe statuses, the stable identifiers of a run.
8. The minimal namespaced permissions of pod deletion.
9. ChaosCenter mode: what would differ. One page.

**Repository**

10. The YAML crate already in the workspace: deterministic output and quoted strings.
11. Generating the JSON Schema from the types.
12. Enforcing the dependency rule in `check`.
13. What Backstage's Kubernetes annotations mean exactly on the pinned version, and the rule that turns each into a selector.
14. How the proxy and the plugin serve a YAML or archive download over `GET`.

## 14. Acceptance

A demo task shows, on fixtures:

1. A draft for a labelled component with declared hints, each field marked with its source, byte-identical across two runs.
2. A refusal with its reason for a resource, a multi-provider API and an edge.
3. An incomplete proposal: the export refuses and writes nothing.
4. One `inferred` field blocks the export until it is supplied.
5. A complete proposal: the package matches its golden files, validates against the pinned CRDs, and is inert.
6. An environment off the allow-list is refused.
7. The adapter builds without `target-core` in its dependency tree.
8. A result attached and shown beside the label; the label and the dossier bytes unchanged.
9. A stored proposal untouched when the snapshot changes; its status reports the drift.
10. The plugin's Experiments section, with no control that writes or executes; the service saw `GET` only.
11. On kind: an exported package runs under the pinned Litmus and its result attaches.

## Appendix A. Pointers checked on 2026-12-30

Starting points, not authority. Re-verify against the version you pin.

- Litmus releases monthly; 3.30.0 dates from June 2026. https://github.com/litmuschaos/litmus/releases
- Since 3.0, ChaosCenter requires probes and attaches them through a `probeRef` annotation; when a YAML with an inline probe is uploaded, it creates the probe itself. https://github.com/litmuschaos/litmus/pull/4366
- ChaosEngine: `engineState` takes `active` or `stop` and defaults to `active`; patching `stop` aborts a running experiment. `annotationCheck`, `appinfo` (`appns`, `applabel`, `appkind`), `chaosServiceAccount`. https://litmuschaos.github.io/litmus/experiments/concepts/chaos-resources/chaos-engine/contents/
- Pod deletion tunables: `TOTAL_CHAOS_DURATION` (15 s by default), `CHAOS_INTERVAL`, `FORCE`, `PODS_AFFECTED_PERC` (0 by default, meaning one replica), `TARGET_PODS`, `SEQUENCE`.
- HTTP probe: `url` is mandatory; headers are inline. https://docs.litmuschaos.io/docs/concepts/probes
