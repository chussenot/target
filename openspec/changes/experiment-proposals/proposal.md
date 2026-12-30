# Proposal

## Why

Every dossier ends on the same unknowns: the catalog cannot show whether a target is
replicated, nor whether its dependents survive without it. TARGET says where to look and then
stops. Each team that wants an answer writes a chaos manifest by hand, without the origin of
the question, the source of each field or safe defaults. This change bridges the label and a
practical check without making TARGET an execution platform. Intent is in
`docs/explanation/brief-experiment-proposals.md`; the design is `docs/explanation/architecture.md`
§12 and ADRs 0017 to 0028, approved at Gate 3 on 2026-12-30, five of them subject to task 3.3
(`docs/explanation/reviews/gate-3.md`, "Outcome").

## What Changes

```
label on a target → dossier → experiment proposal → Litmus package → execution elsewhere → result attached
```

- A contract, `ResilienceExperimentProposal`: a standalone, versioned document in YAML or JSON,
  with a published JSON Schema, a deterministic id, a digest, and the source of every fact it
  states about the world (`declared`, `supplied`, `inferred`, `missing`).
- Generation of a draft for one labelled target, on request, from its dossier and the
  Kubernetes annotations kept with the snapshot, or a typed refusal with its reason.
- Export of a complete proposal as a Litmus 3.33.0 package for operator mode: a stopped
  ChaosEngine, the upstream pod-delete fault file unmodified, a manifest and a README. Or a
  typed refusal, and no file.
- Attachment of a result from a ChaosResult someone exported, with a reading: `supports`,
  `contradicts` or `inconclusive`.
- A computed status for stored proposals: completeness, origin, results. Nothing is stored.
- Four `GET` routes and an Experiments section in the dossier panel of the plugin.
- **One amendment of intent** (ADR 0017): build brief §2 excluded any integration with
  LitmusChaos; TARGET may now generate Litmus resources as files, and nothing more.

Existing routes, documents and command output change by addition only. The dossier keeps its
bytes. One fault, pod deletion; one hypothesis, of kind `replica-tolerance`: that the target
keeps answering while one of its pods is deleted; one platform.

## Capabilities

### New Capabilities

- `experiment-proposal-contract`: the proposal document, its id and digest, the resolution section, validity, completeness, the schema, `proposal validate`, and the directory of stored proposals.
- `proposal-generation`: drafts and typed refusals for one target, the rule table of workload hints, the origin, `proposal draft`.
- `litmus-export`: the package, its inertness, its typed refusals, offline validation, `proposal export`.
- `execution-results`: `result attach`, the result document and its reading, and the three computed facts of a stored proposal with `proposal status`.

### Modified Capabilities

- `http-api`: four routes added (`proposals`, `proposal`, `proposal/package`, `results`); two requirements modified, "Read-only GET endpoint set" and "Response envelope", because their text enumerates the routes and the exceptions.
- `topology-visualization`: an Experiments section added to the dossier panel; no requirement modified, still two views.

`graph-analytics` is not modified. A delta on "Naming rules for analysis output" was prepared
in case the hypothesis kind kept the name the change brief gives it; Gate 3 renamed the kind
to `replica-tolerance` (decision 3) and the delta was removed.

### The split, challenged

The change brief proposes this split and asks that it be challenged. It is kept. The computed
status is three facts with three owners, so it is not given a capability of its own:
completeness stays with the contract, and the origin comparison and the list of results sit in
`execution-results` with `proposal status`, because Slice 4 delivers them together and because
the status exists to say what a result is still worth, of this version or another, on an origin
that still holds or not. The directory of stored proposals sits with the contract, as part of
what "a proposal is a file" means. The one cost: `execution-results` now holds more than its
name says; a rename to `proposal-status-and-results` is the alternative for the gate.

## Not built

- The dependent-tolerance hypothesis. Each probe names the entity it observes, which keeps it possible.
- Any fault but pod deletion: no network latency, packet loss, CPU or memory stress, and no field for them.
- ChaosCenter mode; a second platform or a second export; an abstraction over platforms.
- Bulk generation: a draft is computed for one target, on request.
- Write routes, a store of proposals in the service, a recorded or enforced approval.
- A third view or a list of every stored proposal in the plugin.
- Any control that applies, starts, schedules, stops or approves, in the command line, the service or the plugin.
- Promotion of workload hints into `content` of the snapshot: no new schema version, no new snapshot id.
- Drafts for edges, cycles, multi-provider APIs and Resources that declare no workload; for an API under a label other than `shared-api`; for a Resource under `shared-resource` (Gate 3, decision 16).
- A forced termination of the pods: the fault holds no such parameter (Gate 3, decision 13).
- Headers, tokens or secrets in a probe; a ServiceAccount, Role or RoleBinding in a package.
- An archive built by the service; `annotationCheck` or any claim that a workload owner agreed.
- Any effect of a result on a label, a rank, a dimension or the dossier.

## Impact

- Two new crates, `target-proposal` (the contract, which takes over canonical JSON) and `target-litmus` (the adapter, which depends on the contract alone), and a dependency rule held in `mise run check`.
- New dependencies: schemars 1.2.3, the `serialize` feature of serde-saphyr 3.2.0, and a JSON Schema validator for the tests only. No Kubernetes or Litmus client.
- A committed schema file and `mise run schema`; vendored CRDs and the pod-delete fault file of Litmus 3.33.0, pinned by hash.
- Five commands: `target proposal draft`, `validate`, `export`, `status`, and `target result attach`. Two options on `target serve`: `--proposals-dir`, `--allow-environment`.
- `openapi/target.openapi.json`, the plugin types and the recorded answers grow; `deploy/kubernetes` gains an optional read-only mount.
- New fixtures with Kubernetes annotations; the existing fixtures and golden files keep their bytes.
- The harness installs Litmus on its kind cluster for two tasks outside `check`: about 620 MB of images. The product still executes nothing.
- Build brief §2 changed when Gate 3 approved, on 2026-12-30; the README and `CLAUDE.md` change when the capability ships.
