# Design

## Context

The design was produced in Phase 2 of `docs/explanation/brief-experiment-proposals.md` (the
change brief) and is not repeated here: `docs/explanation/architecture.md` §12 is the design,
and each decision is an ADR in `docs/explanation/decisions/`, 0017 to 0028. All twelve are
**proposed**: Gate 3 approves or changes them, and task 1.1 carries its changes into the specs.
Nothing of this change is built.

Where an ADR differs from the change brief, the specs follow the ADR, and the difference is
listed below for the gate.

## Goals / Non-Goals

**Goals:** the eleven acceptance points of change brief §14, on fixtures, through the real
proxy path and once on the kind cluster; byte-identical drafts, packages and result files;
every existing document, route and command output unchanged except by addition.

**Non-Goals:** the list "Not built" of `proposal.md`. In one sentence: TARGET applies, starts,
schedules, stops and approves nothing, and holds no credential of a cluster.

## Decisions

| Decision | ADR |
|---|---|
| TARGET may generate Litmus resources as files, and nothing more | 0017 |
| Two new crates carry the boundary; the contract crate owns canonical JSON | 0018 |
| The Rust types are the schema; no float in the contract | 0019 |
| Proposals are files in a directory the service only reads; no approval is recorded | 0020 |
| No lifecycle state is stored; id from the question, digest of the content | 0021 |
| Operator mode on Litmus 3.33.0; the upstream fault file is carried unmodified | 0022 |
| The export is inert and explicit and claims no opt-in of the workload owner | 0023 |
| Workload hints are read from `raw` by a fixed rule table | 0024 |
| A result is a file made from an exported ChaosResult, bound by the engine name | 0025 |
| `target.internal/v1alpha1`; sources in a separate `resolution` section | 0026 |
| Probes are HTTP GET without headers, a precondition and a Continuous probe | 0027 |
| A package travels over GET as one JSON document; a section, not a third view | 0028 |

## Where the ADRs differ from the change brief

The specs follow the right-hand column. Each row is a decision for Gate 3.

| Change brief | ADR, and so the specs |
|---|---|
| §5.6: `annotationCheck: "true"` carries the owner's opt-in | Never written: Litmus 3.33.0 ignores it. No text says the owner agreed; the README and the plugin state the absence (0023) |
| §9: an aborted run is `inconclusive`, never `contradicts` | `Stopped` with a failed hypothesis probe reads `contradicts`; a run stopped from outside, a failed precondition and `Error` stay `inconclusive` (0025) |
| §9: a result holds "the time" | The time comes from the ChaosEngine file when given, else "not known". No clock is read (0025) |
| §5.5: the package is self-contained | It carries the upstream ChaosExperiment; applying replaces one already in the namespace and starts an engine waiting for it. Prerequisites are listed, not shipped (0022) |
| §4.3: `declared` selectors are exportable | Only one `key=value` with a non-empty key and value is; several requirements, a set-based form, `!=`, `==` and an empty value are refused as `unsupported-parameter` (0023) |
| §4.3: every field the export needs has one of four sources | Only the six facts about the world have an entry. Fault parameters and probe timings are documented defaults, reviewed with the file (0026) |
| §4.3: the cluster is never in the catalog | `backstage.io/kubernetes-cluster` can name one; it is kept as evidence and the environment stays `missing` until supplied (0024) |
| §5.4, §14 point 9: "origin drift" | "origin: changed": drift already means something else in the glossary (0021) |
| §6: a section named "Target" | Named `workload`; target keeps its meaning, the catalog entity (0026) |
| §5.6: the digest goes in a label | 12 characters in the label, the whole digest in an annotation: a label value holds 63 characters (0021, 0023) |
| §5.6: one allow-list of environments | Two: the proposal's own, checked by completeness, and the exporter's, empty by default (0023) |
| §8: the export reads a complete proposal, nothing else | A complete proposal and the export configuration, the allow-list (0023) |
| §10: the sketched commands and routes | `--allow-environment` on export and on `serve`; `--engine` on `result attach`; `proposal draft` and the draft route also take an edge id (0025, 0028) |
| §6: validation holds preconditions, probes, success and failure criteria | One list of probes and a recovery observation; the precondition is rendered by the export from each probe, and the criteria are the hypothesis's own observations (0027) |
| §5.4: nothing about several environments | One stored proposal per id and directory (0021) |
| Appendix A: 3.30.0, "headers are inline" | 3.33.0; the operator-mode probe has no `headers` field at all (0022, 0027) |

## Decisions settled while specifying

The specs needed answers the brief and the ADRs leave open. Each was settled as follows; Gate 3
lists them.

| Topic | Decision | Reason |
|---|---|---|
| Capability split | Kept: four new, two modified, no fifth | See `proposal.md`. The three facts of the computed status sit in `execution-results`, the stored directory in the contract |
| Target of a `shared-api` draft | The origin keeps the API as target; `workload` and the probes describe the provider; the evidence cites the `api-provision` edge by id | The label is on the API. The id then follows from what was labelled, and the provider is a fact of the draft |
| Labels on an API | `shared-api`, `potential-spof`, `fan-in-hub` and `transit-point` all give a draft on the single provider | Brief §4.4 names `shared-api` only; an API can carry the three others, and a fifth refusal for them would say nothing a reader needs |
| Labels on a Resource with declared hints | `potential-spof`, `fan-in-hub`, `transit-point` and `shared-resource` give a draft | `shared-resource` is to a Resource what `shared-api` is to an API. "Declares workload hints" means: the selector is `declared` |
| Labels with no row in brief §4.4 | `fan-out-hub` and `cluster-coupling` on an entity: refusal `label-not-supported`. No label: `no-label`. A label the target lacks: `label-not-carried`. An API with no provider: `api-without-provider` | The first is about requiring, the second about connectivity; neither is a question a pod deletion answers |
| Default label | First carried among `potential-spof`, `fan-in-hub`, `transit-point`, `shared-api`, `shared-resource`; the answer names it and the others | Phase 2 suggestion, extended to Resources |
| The pointer to the dossier | The target ref and the snapshot id | The contract cannot know the address of a service |
| Exit statuses | A refused draft: `0`, on standard output. A refused export or attachment: `1`, nothing written. `validate`: `0` for a valid document, complete or not; `1` for an invalid one. `status`: `0` when the directory was read | A refusal of a draft is the documented answer for most labels. An incomplete proposal is the normal case |
| Refusals of the export | Six ids: the five of brief §8 and `invalid` | An invalid file must refuse too, and is not "incomplete" |
| `unsupported-fault` on a closed contract | A document whose fault kind is not `pod-delete` is invalid for `validate`, with a reason that says so, and refused as `unsupported-fault` by the export | The contract has one variant; the typed refusal of brief §8 must still be reachable |
| Fault ranges | One pod, or 1 to 99 percent; duration 10 to 600 s; interval from 10 s up to the duration: at most 60 rounds of deletion a run | "Below all" for the redundancy hypothesis. The two bounds are a safety bound, not evidence: the first values, 3600 s and 1 s, allowed hundreds of rounds (Gate 3 review, m3). Open to the operator |
| Fixed tunables | `SEQUENCE` `"parallel"`, `RAMP_TIME` `"0"`, `RANDOMNESS` `"false"`, `POD_TERMINATION_ORDER` `"random"`, `DEFAULT_HEALTH_CHECK` `"true"`, `jobCleanUpPolicy: retain`; `statusCheckTimeouts` with `delay` 2 and the recovery observation as `timeout`. None can be set by a proposal | Each is the default of the fault's code, written so that no default of an installed ChaosExperiment applies; `retain` keeps the logs of the run for whoever exports the result. `random` was read in the source and not run: task 3.3. A timeout of the recovery ends as `Error`, read `inconclusive` (point 4 below) |
| Exported workload kind | `deployment` only; `statefulset` and `daemonset` are valid in a proposal and refused by the export as `unsupported-parameter` | Only `deployment` was run, and "one pod" of a StatefulSet can be its primary. Lifted by a change of the requirement after task 3.3 |
| Layout of a package | `README.md` and `package.json` at the root, the two manifests under `manifests/` | `package.json` beside the manifests made `kubectl apply -f <dir>` and a GitOps directory source fail or half-apply (Gate 3 review, M2). The README gives one command per file, each with `-n` |
| The environment in a package | An annotation of the engine, a member of `package.json` and the first lines of the README, with "TARGET cannot tell which cluster this is applied to." | The environment was checked at export and then left no trace; a namespace and a selector are usually the same in staging and in production (Gate 3 review, M3) |
| Harness and the kube context | Every harness task names the context of the kind cluster it created and refuses to run without it | No script of the repository may start an experiment on the current context (Gate 3 review, m9) |
| Defaults of a draft | One pod, 30 s, every 10 s, graceful, one probe expecting 200, `approvalRequired` true, no allowed environment | The fault's own code default is 30 s (ADR 0023); the rest is the smallest fault |
| Path candidates | `GET` operations without `{` of the OpenAPI definitions of APIs the observed entity provides **as their only provider** | ADR 0027 leaves the multi-provider rule to the spec: which provider answers is ambiguous |
| Proposals directory | The `.yaml` and `.json` files directly in it, not its subdirectories; at most 1,000 files of at most 262,144 bytes | An exported package or a `.git` directory beside the files is then never read. The bounds are a first value: open to the operator |
| Result file already there | Attaching the same ChaosResult again changes nothing and exits `0` | The file name follows from the content |
| `output directory` of an export | Must not exist or be empty | "Never a partial package" also means never a mix with older files |
| Draft over HTTP in YAML | The proposal alone; a refusal is the same refusal as YAML | As the Markdown dossier: the snapshot id travels in `X-Target-Snapshot`, for a client that calls the service directly. The Backstage proxy removes that header (study of workload hints and downloads), so the plugin does not read it: the proposal names its snapshot in its origin |
| Unknown label id on the draft route | `400`; unknown ref or edge id `404` | The existing conventions |
| Unknown ref in `proposals?ref=` | `404`, as the baseline "Problem JSON errors" asks of every route | The first text answered `200` with an empty list. A stored proposal whose target left the snapshot is still listed by the unfiltered route, with origin `gone` (Gate 3 review, m1) |
| Before the first snapshot | Every proposal route answers `503`, the package and the results included | The baseline rule of "Problem JSON errors" stands for every `/api/v1` route; the command line has no such limit |
| First-ingest time beside the hints (ADR 0024) | Shown from the response envelope by the plugin and the JSON output; never written into the proposal | The contract holds no time (ADR 0026, brief §6) |
| The word "redundancy" | Allowed as the hypothesis kind `redundancy` and in the unknown `runtime-redundancy`, nowhere else; "redundant", "alternative path" and "fallback" stay forbidden | ADRs 0021 and 0026 name the kind. See "For the gate" below |
| Offline CRD validator | The `jsonschema` crate, a pinned development dependency of the adapter's tests, with a conversion that closes every object the CRD does not mark as open | One validator for the CRDs and for the schema test of the contract, inside `cargo test`, with no new tool in the harness. Not tried here; the spike used python-jsonschema, which is the fallback |
| Golden packages | Under a `golden/` directory two levels below `fixtures/` | Their `README.md` cannot carry a front matter; `scripts/check-docs.sh` already exempts that path |
| Bead ids | `tgt-xp-<task>`: `tgt-xp-3.4` is task 3.4 of this change | `tgt-1` to `tgt-5` and their children are the 49 closed beads of the MVP |

## Which label gives what

The table of brief §4.4, settled. One fixture per row.

| Target and label | Answer | Fixture |
|---|---|---|
| Component, `potential-spof` or `fan-in-hub` | draft | `workload-hints`: `hub-selector` |
| Component, `transit-point` | draft | `bridge`: `l1` |
| API with one provider, `shared-api` (or one of the three above) | draft on the provider | `proposal-rows`: `orders-api` |
| API with several providers | refusal `multi-provider-api` | `proposal-rows`: `pay-api` |
| API with no provider | refusal `api-without-provider` | `proposal-rows`: `orphan-api` |
| Resource with a declared selector | draft | `proposal-rows`: `cache` |
| Resource without | refusal `resource-without-hints` | `proposal-rows`: `ledger`; `shared-database`: `db` |
| Edge | refusal `edge-target` | `bridge`: `l1 → r1` |
| `cycle-member` | refusal `cycle-member` | `cycle`: `x` |
| `fan-out-hub`, `cluster-coupling` on an entity | refusal `label-not-supported` | `fan-out`: `g`; `bridge`: `l1` |
| No label | refusal `no-label` | `linear-chain`: `a` |
| A label the target does not carry | refusal `label-not-carried` | `star`: `h` with `potential-spof` |

## Fixtures

New fixtures. The existing ones keep their bytes and carry no annotation.

**Catalog fixtures**, in the format of the others, each with the island:

| Name | Shape |
|---|---|
| `workload-hints` | Five consumers `u1` to `u5` (`u1`–`u3` in system `web`, owner `team-web`; `u4`, `u5` in system `mobile`, owner `team-mobile`) each require nine hub components. Every hub has a blast radius of at least 5 over two systems, so carries `potential-spof`. Each hub differs by its annotations: `hub-selector` (label selector `app=hub-selector`, namespace `shop`; only provider of `hub-api`, OpenAPI with `GET /health`, `GET /orders`, `GET /orders/{id}`, `POST /orders`; fan-in 6, so also `fan-in-hub`), `hub-id` (id `hub-id-workload` only), `hub-both` (label selector and id), `hub-name` (none), `hub-empty` (empty selector and namespace), `hub-set` (`app in (hub-set, hub-set-canary)`), `hub-multi` (`app=hub-multi,tier=web`), `hub-invalid` (`app=hub invalid!`), `hub-cluster` (selector, namespace and cluster `prd-eu`) |
| `proposal-rows` | `web` (system `storefront`, owner `team-web`) and `mobile` (system `apps`, owner `team-apps`) both consume `orders-api` (only provider `orders`, which declares a selector and a namespace; OpenAPI with `GET /health` and `GET /orders/{id}`), `pay-api` (providers `pay-a` and `pay-b`) and `orphan-api` (no provider), and both require the Resources `cache` (declares a selector and a namespace) and `ledger` (no annotation). The three APIs carry `shared-api`, the two Resources `shared-resource` |
| `workload-hints-changed` | `workload-hints` where `u5` no longer requires `hub-id` (blast radius 4, label lost) and `hub-both` is absent; `hub-selector` keeps its five consumers |

Every source of brief §4.3 is covered: `declared` (`hub-selector`, `hub-id`, `hub-both`,
`hub-set`, `hub-multi`, `hub-cluster`, `orders`, `cache`), `inferred` (`hub-name`,
`hub-empty`), `missing` (the namespace of `hub-id`, the selector of `hub-invalid`, the four
facts no catalog holds), `supplied` (the proposal files below).

**Proposal files**, set `proposals`, written by hand. `complete` is the draft of `hub-selector`
under `potential-spof`, completed: environment `kind-test`, listed in its own allowed
environments; kind `deployment`; service account `litmus-runner`; one probe at
`http://hub-selector.shop.svc.cluster.local:8080/health` expecting 200.

| Name | Differs from `complete` by |
|---|---|
| `complete-json` | nothing: the same document as JSON |
| `complete-retitled` | its title: same id, another digest |
| `draft-as-generated` | the four facts no catalog holds are `missing` |
| `one-inferred` | it is the draft of `hub-name`, completed but for its selector, still `inferred` |
| `environment-unlisted` | environment `prd-eu`, not in its own list |
| `selector-set-based`, `selector-multi` | the completed drafts of `hub-set` and `hub-multi` |
| `selector-not-equal`, `selector-double-equal`, `selector-empty-value` | its selector, supplied: `app!=hub-selector`, `app==hub-selector`, `app=` |
| `kind-statefulset`, `kind-daemonset` | its workload kind |
| `litmus-other-version` | asks for Litmus `3.32.0` |
| `fault-unknown` | fault kind `network-latency` |
| `markup-title` | a title and a description holding HTML and a `javascript:` link |
| `invalid/…` | one file per rule: `unknown-field`, `status-field`, `float-duration`, `wrong-id`, `value-under-inferred`, `value-without-entry`, `entry-without-field`, `declared-not-following`, `probe-userinfo`, `probe-template`, `probe-post`, `probe-ftp`, `probe-header`, `share-100`, `duration-over-bound`, `interval-under-bound` |

**Litmus files**, set `litmus`, shaped on what task 3.3 observes, the probe pair as the export
writes it included: the ChaosResults `pass`,
`fail-hypothesis`, `stopped-hypothesis`, `stopped-precondition`, `stopped-outside`, `error`,
`awaited`, `verdict-unknown`, `fail-probes-passed`, `extra-probe`, `other-engine`, and the
ChaosEngine `engine-complete`, which gives a last update time.

**Directories**: `stored` (`complete`, `one-inferred`, a result of `pass` for `complete`, a
result that names the digest of `complete-retitled`, and `broken.yaml`, which does not parse);
`stored-duplicate` (`complete` and `complete-retitled`, one id).

**Golden files**: a draft for each of the twelve targets that give one, in YAML and JSON; the
package of `complete`; the result file of each attachable ChaosResult.

## Acceptance traceability

Change brief §14, point by point. Requirement names are those of the specs of this change.

| # | Acceptance point | Requirements |
|---|---|---|
| 1 | A draft for a labelled component with declared hints, each field marked with its source, byte-identical across two runs | `proposal-generation`: "Draft on request for one target", "Workload hints by a fixed rule table", "Deterministic drafts"; `experiment-proposal-contract`: "Resolution section and the four sources" |
| 2 | A refusal with its reason for a resource, a multi-provider API and an edge | `proposal-generation`: "Resource draft only with declared workload hints", "Single-provider API draft on the provider", "Edge refusal", "Refusal is a typed answer" |
| 3 | An incomplete proposal: the export refuses and writes nothing | `litmus-export`: "Typed export refusals that write nothing"; `experiment-proposal-contract`: "Completeness is a function of the document" |
| 4 | One `inferred` field blocks the export until it is supplied | `experiment-proposal-contract`: "Completeness is a function of the document", "Resolution consistency"; `litmus-export`: "Typed export refusals that write nothing" (scenario "One inferred field") |
| 5 | A complete proposal: the package matches its golden files, validates against the pinned CRDs, and is inert | `litmus-export`: "Deterministic export and golden packages", "Offline validation against the pinned CRDs", "Inert engine", "Package files and manifest", "Manifests in a directory of their own" |
| 6 | An environment off the allow-list is refused | `litmus-export`: "Two environment allow-lists", "Environment named in the package, cluster unknown"; `http-api`: "Service allow-list cannot be widened by a request" |
| 7 | The adapter builds without `target-core` in its dependency tree | `litmus-export`: "Export depends on the contract alone" |
| 8 | A result attached and shown beside the label; the label and the dossier bytes unchanged | `execution-results`: "Result attach command", "Reading of a result", "Results never change structural output"; `topology-visualization`: "Results beside the labels" |
| 9 | A stored proposal untouched when the snapshot changes; its status reports the origin as changed | `execution-results`: "Stored proposals are never rewritten", "Origin comparison", "Proposal status command" |
| 10 | The plugin's Experiments section, with no control that writes or executes; the service saw `GET` only | `topology-visualization`: "Experiments section in the dossier panel", "No control that writes or executes"; `http-api`: "Read-only GET endpoint set" |
| 11 | On kind: an exported package runs under the pinned Litmus and its result attaches | `litmus-export`: "Package runs under the pinned Litmus"; `execution-results`: "Result attach command" |

Cross-cutting rules of the brief, and where they are held:

| Rule | Requirements |
|---|---|
| Byte-identical drafts, packages and result files | `proposal-generation`: "Deterministic drafts"; `litmus-export`: "Deterministic export and golden packages"; `execution-results`: "Deterministic attachment" |
| Never a partial package, never a file written on refusal | `litmus-export`: "Typed export refusals that write nothing", "Export command and input" |
| Supports, contradicts, inconclusive; never proves; "Potential" stays | `execution-results`: "Wording of results"; `proposal-generation`: "Wording of generated text"; `topology-visualization`: "Experiment wording in the interface" |
| The dossier and every existing document byte-identical | `proposal-generation`: "Generation changes no existing document"; `execution-results`: "Results never change structural output" |
| GET only, no control that writes or executes | `http-api`: "Read-only GET endpoint set", "Proposals directory is optional and only read"; `topology-visualization`: "No control that writes or executes" |
| Every typed refusal of brief §4.4 and §8 | `proposal-generation`: "Refusal is a typed answer" lists the eight ids; `litmus-export`: "Typed export refusals that write nothing" lists the six |

## For the gate: ambiguities and contradictions found

Between the change brief, the ADRs and the baseline specs. None is settled silently: each has
a row above or a line here.

1. **The word "redundancy".** The baseline requirement "Naming rules for analysis output" of
   `graph-analytics` forbids "redundancy" in "any output generated by the tool", and "Dossier
   wording rules" allows it only in the unknowns entry. The change brief and ADRs 0021 and 0026
   name the hypothesis kind `redundancy`, and the id of a proposal is computed from that word.
   The specs allow it as that identifier only. A proposal is an output generated by the tool,
   so the baseline sentence forbids it: the delta `specs/graph-analytics/spec.md` of this
   change MODIFIES that requirement, with its full text and its three scenarios, and adds the
   exception for the identifier. The gate either accepts the delta or renames the kind, for
   example to `replica-tolerance`, which changes ADR 0021's key before any id exists and makes
   the delta unnecessary.
2. **"Exactly these routes".** The baseline requirement "Read-only GET endpoint set" lists the
   routes exhaustively, and "Response envelope" lists its exceptions. Both are MODIFIED here,
   and with "Naming rules for analysis output" they are the only three existing requirements
   whose text changes. Their existing scenarios are kept unchanged. "Read-only GET endpoint
   set" is the baseline text with the four routes and "proposal ids" added. "Response
   envelope" keeps its first sentence word for word; its list of exceptions moves, word for
   word and with one exception added, into the ADDED requirement "Envelope exceptions",
   because strict validation refuses a requirement text over 500 characters and the baseline
   text plus one exception is longer. The first version of this delta had instead dropped
   three phrases of the baseline ("an object or a list", "without `data`", "compares two
   snapshots"): restored (Gate 3 review, M4).
3. **A time beside the hints.** ADR 0024 says a draft prints the first-ingest time of the
   snapshot beside the hints; ADR 0026, architecture §12.4 and the brief say a proposal holds
   no time. Settled above: the time is shown around the document, never in it.
4. **`Fail` with every probe passed.** ADR 0025's table reads it `inconclusive` by its last
   row. It is what a failed post-fault health check would give, which is closer to a
   contradiction of "the pods come back". Read, not run: task 3.3 observes it before the
   reading table is fixed.
5. **Brief §4.4 is silent** on `fan-out-hub`, on `cluster-coupling` and `shared-resource` on an
   entity, on an API that carries another label than `shared-api`, and on an API with no
   provider. Settled above.
6. **`unsupported-fault` cannot be reached** through a contract with one fault variant and
   closed types unless the reader is lenient on that one field. Settled above; the alternative
   is to drop the refusal from brief §8.
7. **ADR 0020's bounds** on the number and size of files have no value. Settled above with
   first values.
8. **ADR 0028** makes the package and the results independent of any snapshot, and the
   baseline answers `503` on every `/api/v1` route before the first snapshot. Kept: these two
   routes also wait for the first snapshot.
9. **Acceptance point 1, "each field marked with its source"**, holds for the six facts about
   the world, not for the fault and the timings (ADR 0026).
10. **The share of pods.** Whether a percent below 100 can still select every pod of a small
    workload is not known (read, not run). The README already says that with one replica "one
    pod" is every pod; task 3.3 runs the rounding on two replicas.
11. **`.claude/agents/spec-writer.md`** pointed at the archived change and at
    `openspec/specs/` as the place to write. Fixed with this change.

## Risks / Trade-offs

See `docs/explanation/risks.md`, R35 to R59. Those that shape the task order: R36 (the CRD
schemas are half open), R44 (620 MB of images) and R53 (the probe pair was never run as a
pair) put the Litmus harness and the confirmation on kind right after the gate, before a line
of the contract and before a golden file exists; R50 (the OpenAPI splice and the moved module
were not run) makes the splice wait for the schema file alone and the move the first code of
Slice 1; R39 (the prevalence of hints is unknown) is why the draft, not the package, is the
first thing the plugin shows.

## Critical path and parallel work

No slice waits for a whole slice. Each slice but the first waits for one bead, the gate (task
1.1), and a task waits for the tasks it needs, in its slice or not, as
`scripts/beads-from-tasks.py` lists them. A slice is closed when all its tasks are. Its
documentation task (1.10, 2.7, 3.11, 4.8, 5.11) therefore holds the close of its slice and the
independent review, 6.5, which reads the documentation, and no task of a later slice.

This replaces the first plan, where each slice waited for the whole of the one before: the
documentation tasks were on the path, the confirmation on kind waited for the whole contract,
and the OpenAPI splice for Slices 2 to 4 (Gate 3 review, M7).

Critical path, the longest chain of blockers, 23 tasks: 1.1 → 1.11 → 1.2 → 1.3 → 1.4 → 1.5 →
1.6 → 3.4 → 3.5 → 4.2 → 4.3 → 4.6 → 5.2 → 5.4 → 5.5 → 5.6 → 5.7 → 5.8 → 5.9 → 6.2 → 6.4 → 6.5 →
6.6. It is counted in tasks: no task is estimated in time. 1.7 can stand for 1.6 on it.

What blocks what:

- 1.1, Gate 3, is the operator's and blocks everything: before it, the ready queue holds 1.1
  and its slice, nothing else.
- 1.11, the workspace version against the tags, blocks 1.2 and 2.1, so that no artefact copies
  a version that is about to change. The number is the operator's.
- 1.2, the moved module and the dependency rule, blocks every line of code of the change.
- 3.1, 3.2 and 3.3 wait for the gate alone. 3.3, the confirmation on kind, is third in its
  chain, where 3.4, the first code that reads what it confirms, is eighth: what the run
  contradicts amends an ADR before any code or golden file depends on it. 3.3 blocks 3.4 and
  4.1, the ChaosResult fixtures.
- 5.1, the OpenAPI splice (R50), waits for 1.8, the schema file, alone: ninth in its chain,
  where 5.2, the first route, is thirteenth.
- 6.6, the experiment gate, is the operator's and is the last bead: nothing waits for it.

Work that can run beside the path: 3.1 and 3.2 then 3.3, from the gate on; 2.1 beside 1.2 to
1.5; 1.7 beside 1.6, then 1.8 and 1.9; 2.2, 2.3 and 2.4 beside each other once 1.6 is done,
then 2.5 and 2.6; 5.1 once 1.8 is done; 3.6 beside 3.5; 3.7 to 3.10 beside 4.2 to 4.6; 4.1 once
3.3 and 1.5 are done, 4.4 and 4.5 beside 4.2 and 4.3; 4.7 beside 5.2; 5.3 beside 5.2 and 5.4;
5.10 beside 5.4 to 5.9; 6.1 once 3.10 and 4.3 are done; 6.3 once 2.6, 3.8 and 4.6 are done; the
five documentation tasks, each once its slice's code is done, all before 6.5. Tasks that share
the Rust workspace are still done one at a time by one agent to keep commits clean.

## Open Questions

For the operator. None blocks the writing of the plan; the first three change what gets built.
The gate packet, `docs/explanation/reviews/gate-3.md`, section 1, is the list that counts: it
holds these and those the independent review added, sixteen in all, each with a recommendation.

1. Accept the residual of ADR 0023 (no opt-in of the workload owner), or require an owner-level
   control before any export?
2. Accept `Stopped` with a failed hypothesis probe as `contradicts` (ADR 0025)?
3. The word "redundancy" as the kind of the hypothesis (point 1 above).
4. The API group `target.internal`: is there a domain the operator owns? Costly to change after
   the first exported package.
5. Which environments go on the allow-list. The fixtures and the kind run use `kind-test`.
6. How the proposals directory reaches the container (ADR 0020), and whether a read credential
   for that repository is acceptable in the pod.
7. One stored proposal per id and directory: acceptable, or must one question be stored for
   several environments side by side?
8. Every signed-in Backstage user sees the namespaces, selectors, in-cluster addresses and
   service account names of stored proposals (extension of ADR 0008): acceptable?
9. The hint count on the real snapshot (`mise run hints-count`) has not been shared. It informs
   R39, the promotion of hints into `content` and how many declared selectors the export can
   express.
10. The bounds of the proposals directory and of the fault (duration 10 to 600 s, interval from
    10 s) are first values; forced termination and the kinds other than `deployment` belong
    to the same decision.
11. Carry the upstream ChaosExperiment in the package, or reference it (ADR 0022, R40).
12. A refusal answered `200`, and `503` on the package and the results before the first
    snapshot.
13. A result whose time is "not known" without `--engine` (ADR 0025).
14. Run tasks 3.1 to 3.3 on kind before approving ADRs 0022 to 0027, or approve subject to
    them.
15. The workspace version against the tags `v0.1.0` and `v0.2.0` (task 1.11).
16. Scope the brief did not ask for: drafts for an API under a label other than `shared-api`,
    for a Resource under `shared-resource`, and YAML refusals over HTTP. Left in the specs;
    the packet recommends removing them from the first iteration.
