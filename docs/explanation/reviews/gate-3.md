---
title: Gate 3
description: The outcome of the gate, the decisions for the operator, departures from the change brief, open risks, the independent review, the critical path and what will not be built, for the change "experiment proposals" after its Phases 0 to 3.
audience: maintainers
status: approved
updated: 2026-12-31
---

# Gate 3

## Outcome

**Outcome (2026-12-30): approved, by one instruction.** The operator did not answer the
sixteen decisions of section 1 one by one. The answer was one instruction: make a
recommendation for every decision and follow them, with the operator's agreement. The
recommendations of section 1 are therefore followed, as below. Where a recommendation was
conditional, its firm form is followed, and the table says who made it firm.

| # | Followed as |
|---|---|
| 1 | Accepted: an export with no opt-in of the workload owner, for the environments of decision 6 only |
| 2 | Accepted, **subject to task 3.3**: `Stopped` with a failed hypothesis probe reads `contradicts`, and the row stays marked pending until the pair has run |
| 3 | Renamed: the hypothesis kind is `replica-tolerance` wherever it is an identifier or the name of the kind. The delta prepared on `graph-analytics` is removed. The change brief keeps its own word |
| 4 | Accepted: the package carries the upstream ChaosExperiment, unmodified, under `manifests/` |
| 5 | `target.internal` is kept. **Made firm by the author**, not by the operator: the recommendation was a domain the operator owns if there is one, and none is known to the author. Until task 1.2 lands it can change at no cost |
| 6 | The allow-list of whoever exports holds `kind-test` only until the experiment gate; the operator's non-production names come then. An environment that is a name bound to no cluster is accepted |
| 7 | Accepted: one stored proposal per id and directory |
| 8 | Accepted: every signed-in Backstage user sees the namespaces, selectors, in-cluster addresses and service account names of stored proposals. **Made firm by the author**, on an assumption the operator did not state: that the audience of the operator's Backstage is its engineers |
| 9 | The proposals directory reaches the pod by a volume filled by hand or by a ConfigMap. The git-sync sidecar is not built now |
| 10 | The hints stay in `raw`. The count on the real catalog was not shared: it is **still asked of the operator**, before Slice 2 |
| 11 | Accepted: a refusal is answered `200` with a typed body, and the package and results routes answer `503` before the first snapshot |
| 12 | Accepted: the time of a result is "not known" without `--engine` |
| 13 | The bounds are accepted: duration 10 to 600 s, interval from 10 s, at most 60 rounds. A forced termination is left out of the first iteration: the fault holds no termination parameter and the export always writes `FORCE` as `"false"`. `deployment` is the only exported kind until task 3.3 |
| 14 | ADRs 0017, 0018, 0019, 0020, 0021, 0026 and 0028 are approved. ADRs 0022, 0023, 0024, 0025 and 0027 are approved **subject to task 3.3**: each says so in its first line |
| 15 | The workspace version is set to 0.2.0, the latest tag, by task 1.11, before task 1.2. Not done with this outcome: the workspace still says 0.1.0 |
| 16 | The three extensions are removed. A draft for an API under a label other than `shared-api`, and for a Resource under `shared-resource`, is refused with `label-not-supported`. A refusal over HTTP is JSON whatever the format asked |

**After task 3.3 (2026-12-30).** The run on kind left two questions and the code a third. They
are settled by the same instruction of the operator, follow the recommendation, and can be
reopened like the others:

- **Decision 2 is narrowed.** A run whose ChaosResult holds no `status.history.targets` deleted
  nothing and reads `inconclusive`, even when its hypothesis probe failed. The rest stands
  ([confirmations](../studies/litmus-confirmations.md), case `pair-before-two`).
- **Decision 13, the kinds.** Both others passed. The export still takes `deployment` only: "one
  pod" of a StatefulSet can be its primary, and the first iteration needs one kind. Here the
  recommendation differs from the study's, which proposed to lift the limit.
- **A probe URL with a query or a fragment is refused** ([ADR 0027](../decisions/0027-http-probes-get-only.md)).
  A token there would reach the package. The price: a health endpoint that needs a query cannot
  be probed.

**After the full run (2026-12-31).** A default was changed after the gate, on a measurement:
a draft writes one attempt for each check of a probe, not three
([ADR 0027](../decisions/0027-http-probes-get-only.md#amendment-one-attempt-a-check)). The operator
agreed to it on 2026-12-31: "Ok pour 1 tentative par défaut".

**The operator can reopen any of the sixteen.** The last column of section 1 says what the
other choice costs, where the packet priced it. Three of those costs depend on when: the kind
of decision 3 is part of the id, so a rename after the first stored proposal renames every
stored proposal, engine and result file; the group of decision 5, after the first stored
proposal or exported package, changes every `apiVersion`, label key and annotation key, and
stored files are rewritten by hand; adding the `forced` of decision 13 later is an addition to
the schema and changes no id.

**Still asked of the operator.** The count of workload hints on the real catalog (decision
10), before Slice 2. And the experiment gate, task 6.6, at the end of the plan: one package
run on a non-production cluster by whoever owns the namespace, with the environment names of
decision 6.

**Recorded with this outcome**, which is task 1.1:

- [Build brief](../brief.md) §2 is amended as
  [ADR 0017](../decisions/0017-litmus-resources-as-files.md) states. The README, `CLAUDE.md`
  and the boundaries of the architecture are not: they state what is built, and nothing of
  this change is.
- ADRs 0017 to 0028 carry `status: approved`. The plan said "accepted"; `approved` is the
  word the documentation uses for it.
- Decisions 3, 13 and 16 changed the texts: four delta specs, `design.md`, `proposal.md`, the
  plan, ADRs 0021, 0023 and 0028, architecture §12 and the risks. The change now holds six
  delta specs and modifies two baseline requirements, both of `http-api`.
- Task 1.11 names the number of decision 15 and how it is verified.

**Settled by the author while recording, not by the operator.** Each can be reopened:

- Decision 13: the fault has no termination parameter at all, where a parameter with one
  value was the other way of leaving `forced` out.
- Decision 16, Resources: the hints are judged before the label, so a Resource that declares
  no workload is refused with `resource-without-hints` under any label, and
  `label-not-supported` answers `shared-resource` on a Resource that declares one. Without
  `--label`, the default label is chosen by kind.
- Decision 16, fixtures: no fixture changed its shape. `cache` of `proposal-rows` is the
  refusal row under the default configuration, and gives its draft, as `orders-api` gives its
  refusal under `potential-spof`, with the potential-SPOF floor set to 2.
- Decision 16, refusals: the packet said to decide the HTTP route and the command line
  together, and the answer names HTTP. The command line keeps a refusal in the format asked.

**Found while recording.** The identifier `runtime-redundancy`, which the built dossier prints
and a draft cites, is not renamed: it is not new. The baseline requirement "Naming rules for
analysis output" of `graph-analytics` has no exception for it; the exception is in "Dossier
wording rules" of `target-dossier`. The two baseline texts disagree to the letter, and this
change does not settle it (`design.md`, "For the gate", point 1).

**Verified after recording**, on 2026-12-30 in a cloud session, on the tree of this outcome,
which is not committed:

| Command | Last line |
|---|---|
| `openspec validate --all --strict` | `Totals: 9 passed, 0 failed (9 items)` |
| `mise run check-docs` | `check-docs: 118 pages, front matter, sections and nav all consistent` |
| `mise run docs-build` | built, strict, no warning of a link or an anchor |
| `mise run lint-scripts` | `pins_test: ok` |
| `mise run check` | exit 0. The record touches no production code |
| `scripts/beads-from-tasks.py experiment-proposals` | `tgt-xp-6.6`: four beads took the new text of their task, 1.11, 2.4, 2.6 and 3.8; run again after the close, it left `tgt-xp-1.1` closed |
| `bd stats` | 109 issues: 59 open, 50 blocked, 50 closed, 9 ready |
| `bd ready` | the six slices, and tasks 1.11, 3.1 and 3.2 |
| `bd dep cycles` | `✓ No dependency cycles detected` |

Not verified: see "Not verified" at the end of this page, which still holds.

## The packet, as the operator read it

Everything from here on is the packet as it stood when the operator answered, kept as a
record of its day: "all proposed", "seven delta specs" and "the only one ready" were true
then.

**Summary.** The change [experiment proposals](../brief-experiment-proposals.md) is researched,
designed, specified and planned, and nothing of it is built. The research overturned one
safety item of the brief, the opt-in of the workload owner, which Litmus 3 does not have, and
the independent review found no boundary violation and no blocker, nine major findings and
twelve minor ones.

Covers Phase 0 (preparation), Phase 1 (four [studies](../studies/index.md) and the count of
workload hints), Phase 2 ([architecture](../architecture.md) §12, ADRs
[0017 to 0028](../decisions/index.md), all proposed, [risks](../risks.md) R35 to R59) and
Phase 3 (the change
[`experiment-proposals`](../../../openspec/changes/experiment-proposals/proposal.md): seven
delta specs, 54 tasks, 60 beads).

## 1. Decisions for the operator

*Answered on 2026-12-30: the outcome is in "Outcome", at the top of this page.*

Sixteen. The first fourteen are those the independent reviewer listed; 15 and 16 come from
its findings M8 and m12. **Every recommendation is a proposal of the author of this packet,
not a decision**: nothing below is settled, and the specs describe the left-hand choice only
so that there is a text to approve or to change.

| # | Decision | Recommendation (a proposal) | Cost of the other choice |
|---|---|---|---|
| 1 | Accept an export that carries **no opt-in of the workload owner** ([ADR 0023](../decisions/0023-inert-export-without-owner-opt-in.md), R35), or stop at the proposal | Accept, for the environments of decision 6 only. What is left is a stopped engine, two allow-lists of names, a precondition probe and the service account: consent for a namespace, not for a workload | Stopping at the proposal removes the residual and with it Slice 3, the package route, the preview in the plugin and both runs on kind: the feature becomes a document and each team still writes its manifest by hand |
| 2 | A run that ends `Stopped` with a failed hypothesis probe **reads `contradicts`** ([ADR 0025](../decisions/0025-results-come-in-by-file.md)), which refines change brief §9 | Accept subject to task 3.3: the pair of probes the export writes was never run as a pair, and the row is marked pending | Reading every `Stopped` as `inconclusive`, as §9 says: with `stopOnFailure: true` on the hypothesis probe no run can ever contradict; with `false`, deletion goes on after the target stopped answering |
| 3 | The hypothesis kind is named **`redundancy`**, a word the baseline forbids in any output, or it is renamed before any id exists | Rename, for example `replica-tolerance`: the baseline requirement keeps its text and the wording rule keeps no exception. The delta that carves the exception out is prepared in case the name stays (`specs/graph-analytics/spec.md`) | Keeping the name: one more MODIFIED baseline requirement and an exception to explain to every reader. Renaming later: the kind is part of the id (ADR 0021), so every stored proposal, engine name and result file changes its name |
| 4 | **Carry** the upstream ChaosExperiment in the package, or **reference** it ([ADR 0022](../decisions/0022-operator-mode-litmus-3-33.md), R40) | Carry it, unmodified, under `manifests/`, applied by a command that names the namespace | Referencing it: nothing can be replaced by applying a package, and the fault's image, command and defaults are then whatever the namespace holds; the installed one sets `FORCE` to `"true"` |
| 5 | The API group **`target.internal`**, or a domain the operator owns ([ADR 0026](../decisions/0026-contract-identity-and-resolution-section.md)) | A domain the operator owns, if there is one; else keep `target.internal` | Changing it after the first stored proposal or exported package: every `apiVersion`, label key and annotation key changes, and stored files must be rewritten by hand |
| 6 | **Which environments** go on the allow-list, and whether an environment that is a name bound to no cluster is enough (R52) | `kind-test` only until the experiment gate; then the operator's non-production names. Accept the name: it is now written in the engine, in `package.json` and at the top of the README | Binding a package to a cluster needs something TARGET can check there: a second precondition of another probe type and more permissions for the account. Not designed |
| 7 | **One stored proposal per id and directory** ([ADR 0021](../decisions/0021-lifecycle-computed-id-and-digest.md), R58) | Accept: one directory per environment | Storing one question for several environments side by side puts the environment in the id: the key of ADR 0021 changes, and two files with one id are no longer a mistake to report |
| 8 | **Every signed-in Backstage user** sees the namespaces, selectors, in-cluster addresses and service account names of stored proposals (extension of [ADR 0008](../decisions/0008-service-token-visibility.md), R42) | Accept if the audience of the operator's Backstage is its engineers | Restricting it needs the identity of the user in the service, which the proxy does not forward: a permission integration that is not designed |
| 9 | **How the proposals directory reaches the pod**, and whether a read credential for a git repository is acceptable there ([ADR 0020](../decisions/0020-proposals-are-files.md), R42) | Start with a volume filled by hand or a ConfigMap: no new credential. Decide the git-sync sidecar when there are proposals to show | A sidecar from the start: a credential and egress to the git host in a pod that has neither today; none of the three ways was run |
| 10 | **Share the count of workload hints** (`mise run hints-count`), and say whether hints move into `content` of the snapshot ([ADR 0024](../decisions/0024-workload-hints-from-raw.md), R38, R39) | Share the count before Slice 2 starts; it now also says how many declared selectors the export can express. Keep hints in `raw` until the count shows they are common | Hints in `content`: a new schema version and new snapshot ids for every catalog, in exchange for hints that are never stale. Without the count, Slice 2 is designed on fixtures alone |
| 11 | A **refusal answered `200`** with a typed body, and **`503` on the package and the results** before the first snapshot ([ADR 0028](../decisions/0028-package-as-one-json-document.md)) | Accept both: a refusal is the documented answer for most labels, and one rule for every `/api/v1` route is simpler than two | A `4xx` for a refusal makes the plugin treat the normal case as an error. Serving the two routes without a snapshot is an exception to the baseline "Problem JSON errors" |
| 12 | A result whose **time is "not known"** when no ChaosEngine file is given (ADR 0025) | Accept: the ChaosResult holds no time, and no clock is read | Requiring `--engine` refuses a real result whose engine was deleted; recording the time of the command shows the time of an attachment where a reader expects the time of a run |
| 13 | **Fault bounds**: duration 10 to 600 s and interval from 10 s, at most 60 rounds a run; **forced termination**; **kinds other than `deployment`** | Accept the bounds as a safety bound. Leave `forced` out of the first iteration unless there is a use for it. Export `deployment` only until task 3.3 has run the two others | Wider bounds: the first values, 3600 s and 1 s, allowed hundreds of rounds. Dropping `forced` now and adding it later is an addition to the schema and changes no id. Exporting a StatefulSet unrun: "one pod" can be its primary |
| 14 | **Run tasks 3.1 to 3.3 on kind before approving ADRs 0022 to 0027**, or approve them subject to those tasks | Approve 0017 to 0021, 0026 and 0028 now, and 0022 to 0025 and 0027 subject to 3.3. The plan now puts 3.1 to 3.3 right after the gate, before any code that reads what they confirm | Running first keeps the gate open for the runs on kind, about 620 MB of images and no production code; the three tasks then lose their blocker on `tgt-xp-1.1`. Approving outright risks an accepted ADR amended a few tasks later |
| 15 | **The workspace version against the tags**: `Cargo.toml` and `target --version` say 0.1.0, the tags `v0.1.0` and `v0.2.0` exist (R59) | Set the workspace to the version of the latest tag before task 1.2, and bump with each tag from then on. The number is yours: nothing was bumped here | Leaving it: every proposal, engine label and `package.json` of the change names tool version 0.1.0 from a tree that is after `v0.2.0`, and "same tool version, same bytes" names the wrong version |
| 16 | **Scope the brief did not ask for**: drafts for an API under a label other than `shared-api`; drafts for a Resource under `shared-resource`; refusals as YAML over HTTP | Remove the three from the first iteration: brief §1 asks for one fault and the smallest scope. **The specs were left as they are**: this is yours to confirm | See the table below |

Decision 16, the cost of removing each. All three are in
[`design.md`](../../../openspec/changes/experiment-proposals/design.md), "Decisions settled
while specifying".

| Extension | Where it is | Cost of removing |
|---|---|---|
| A draft for an API that carries `potential-spof`, `fan-in-hub` or `transit-point`, not only `shared-api` | `proposal-generation`, "Single-provider API draft on the provider"; one row of "Which label gives what" | One sentence of the requirement and its scenario; the refusal `label-not-supported` then answers these, with no new reason id. No fixture is lost: `orders-api` stays for `shared-api` |
| A draft for a Resource under `shared-resource` | `proposal-generation`, "Resource draft only with declared workload hints", "Default label" | One label less in two requirements; the fixture `cache` then needs another label or becomes a refusal row. Brief §4.4 names Resources "that declare workload hints" without a label, so a Resource under the three other labels stays |
| A refusal as YAML when `format=yaml` | `http-api`, "Proposal as YAML over HTTP" | Four words of the requirement; a refused draft then answers JSON whatever the format. The command line keeps its YAML refusal or loses it the same way: decide both together |

## 2. Departures from the change brief

Where an ADR differs from the change brief, the specs follow the ADR. The sixteen are in
[`design.md`](../../../openspec/changes/experiment-proposals/design.md), "Where the ADRs
differ from the change brief", with the ADR of each.

| Brief | Departure |
|---|---|
| §5.6 `annotationCheck` carries the owner's opt-in | Never written: Litmus 3.33.0 ignores it. No text says the owner agreed (decision 1) |
| §9 an aborted run is never `contradicts` | `Stopped` with a failed hypothesis probe reads `contradicts` (decision 2) |
| §9 a result holds the time | From the ChaosEngine file, else "not known" (decision 12) |
| §5.5 the package is self-contained | It carries the upstream ChaosExperiment and lists what the cluster must have (decision 4) |
| §4.3 `declared` selectors are exportable | Only one `key=value` is; the rest is refused |
| §4.3 four sources for every field | For the six facts about the world only; fault and timings are documented defaults |
| §4.3 the cluster is never in the catalog | An annotation can name one; it is kept as evidence and the environment stays `missing` |
| §5.4, §14 "origin drift" | "origin: changed": drift already means something else |
| §6 a section named "Target" | Named `workload` |
| §5.6 the digest in a label | 12 characters in the label, the whole digest in an annotation |
| §5.6 one allow-list | Two: the proposal's own and the exporter's, empty by default |
| §8 the export reads a complete proposal and nothing else | And the export configuration, the allow-list |
| §10 the sketched commands and routes | `--allow-environment`, `--engine`, and an edge id on the draft |
| §6 preconditions, probes, success and failure criteria | One list of probes and a recovery observation; the precondition is rendered by the export |
| §5.4 silent on several environments | One stored proposal per id and directory (decision 7) |
| Appendix A: 3.30.0, inline headers | 3.33.0; the probe has no `headers` field |

Since the review, three more, each from a finding: the two manifests of a package sit in
`manifests/` (M2); the export takes the kind `deployment` only (m5); the fault is bounded to
60 rounds (m3). And one departure from the how-to of gate reviews: the resolutions below are
not committed, on instruction, so the table of section 4 cites no commit.

## 3. Open risks

[R35 to R50](../risks.md) are those of the design. The review added R51 to R59, and extended
R40 (the fault file names no namespace) and R50 (seven parts not run, not two). The five that
weigh most:

- **R35**: Litmus 3 has no opt-in of the workload owner, and what replaces it is consent for
  a namespace. Decision 1.
- **R51**: the selector can match the pods of several workloads, so a deleted pod that is not
  behind the probe URL would read `supports`; the README says it and nothing checks it.
- **R52**: the environment is a name checked once at export; a package for staging applies
  cleanly to production, and TARGET cannot tell which cluster it is applied to.
- **R53**: the pair of probes the export writes was never run as a pair, and a hypothesis
  probe that fails before the first deletion would read `contradicts`. Task 3.3.
- **R54**: the fault calls the pod delete API (read, not run), so a PodDisruptionBudget most
  likely does not hold back a round. Task 3.3.

Also new: R55 (two proposals on one workload can run at once), R56 (the fault image is a
mutable tag, pulled every time through a redirect), R57 (the eleven published rules include
`pods/exec` and `deletecollection`, which one run did not need), R58 (a duplicate file hides
both proposals), R59 (the tool version, decision 15). R39 is unchanged: the count of hints on
the real catalog has not been shared.

## 4. Independent review

A fresh-context reviewer read the brief, the studies, the ADRs, the specs, the plan and the
beads. **No boundary violation and no blocker**: nothing in the design applies, starts,
schedules, stops or approves, no route answers another method than `GET`, and the adapter
depends on the contract alone.

What the reviewer verified itself, by running it:

- fetched again the pod-delete fault file and the CRD file of Litmus 3.33.0: both SHA-256
  are those the specs and ADR 0022 record;
- read `run.log`, `run-failures.log` and `run-precondition.log` of
  `spikes/litmus-semantics/samples/` against what the study says of them;
- ran again the self-test of the dependency rule (`spikes/proposal-contract/deps-rule`): the
  eleven ways of breaking the rule are caught;
- ran again the spike of the workload hints: a re-ingest with an annotation changed gives the
  same snapshot id and `raw` keeps the old value.

Everything else was read, not run.

| Id | Finding | Resolution |
|---|---|---|
| M1 | The selector can match more than the workload under test; "exactly one equality requirement" did not exclude `!=` or an empty value | **Resolved in the text.** `litmus-export`, "Selector form the export accepts": only `key=value` with a non-empty key and value; `!=`, `==`, a key alone and an empty value refused as `unsupported-parameter`; three fixtures in `design.md`. The README says the selector may span several workloads and that the reading assumes the deleted pod serves the probe URL. ADRs 0023 and 0024 corrected; R51. The limit itself is not removed: nothing checks which pod was deleted |
| M2 | The fault file names no namespace; `package.json` beside the manifests breaks a directory apply | **Resolved.** The manifests are in `manifests/`; "README apply commands": one command per file with `-n`, none on a directory, the root is not a GitOps source. ADR 0022, architecture §12.6, the package route and the plugin spec follow; R40 extended |
| M3 | The environment vanishes after the export; the allow-list protects against a typo only | **Resolved in the text.** "Environment named in the package, cluster unknown": an annotation of the engine, `package.json`, the top of the README with "TARGET cannot tell which cluster this is applied to." ADR 0023 no longer overstates the allow-lists; R52. Whether a name is enough is decision 6 |
| M4 | The MODIFIED "Response envelope" dropped three phrases of the baseline | **Resolved, with a constraint to know.** The first sentence is the baseline, word for word; the list of exceptions moved, word for word and with one added, into the ADDED "Envelope exceptions": strict validation refuses a requirement text over 500 characters, and the baseline plus one exception is longer. "Read-only GET endpoint set" is again the baseline text with the routes added. `design.md` says so |
| M5 | "Ran" with no kept output in the two Litmus studies | **Partly resolved.** Found and copied to `spikes/litmus-operator-mode/samples/`: for run 1 the ChaosResult, the engine and both logs; for run 2 the engine as applied, with `annotationCheck`, and the ChaosResult. Not found anywhere: the output of the 13 dry runs, the engine that started by itself, the experiment log of run 2, `labelMatchMode` and `initialDelaySeconds` refused. Those now read "ran, output not kept" in the studies, ADRs 0022, 0023, 0027 and risks R37, R40, and task 3.3 runs them again. Nothing was run again here |
| M6 | The probe pair was never run as a pair; a failure before the fault would read `contradicts` | **Recorded, to be run.** Both runs are in task 3.3. ADR 0025 marks the row pending and states the open point; ADR 0027 and the study say the probes were run alone; `execution-results`, "A contradicts reading states its limit"; R53. Decision 2 |
| M7 | Risk-retiring work sat late; documentation was on the critical path | **Resolved.** No slice waits for a whole slice: 3.1 to 3.3 wait for the gate alone, 5.1 for 1.8, and the documentation tasks hold their slice and the review 6.5 only. Dependencies in `scripts/beads-from-tasks.py`, applied to the beads; no cycle. Section 5 |
| M8 | The tool version is 0.1.0 against the tags `v0.1.0` and `v0.2.0` | **Recorded for the operator, not decided.** The status page states the fact; task 1.11, second after the gate; R59; decision 15. The version was not bumped |
| M9 | Missing deliverables | **Resolved.** This packet; "Experiment proposals, Phases 0 to 3" in [Status](../../reference/status.md); `scripts/count-workload-hints.py` counts the declared label selectors by shape, in JSON and as a table, with its how-to |
| m1 | `proposals?ref=<unknown>` answered `200` against the baseline | **Resolved**: `404`, as on every route; a stored proposal whose target left the snapshot is still listed without the filter, with origin `gone` |
| m2 | The proxy removes `X-Target-Snapshot` | **Resolved**: "Snapshot header is not for the plugin"; the plugin reads the snapshot from the proposal and the JSON answers. ADR 0028 says so |
| m3 | 3600 s with an interval of 1 s allows hundreds of rounds | **Resolved as a proposal**: 10 to 600 s, interval from 10 s, at most 60 rounds. Decision 13 |
| m4 | Five tunables without a value; a vacuous sentence in ADR 0023 | **Resolved**: "Fixed tunables and the recovery observation" gives each value and maps the recovery observation to `statusCheckTimeouts`; the sentence of ADR 0023 is replaced by what the contract cannot express. `random` and `retain` are first values: `random` was read, not run |
| m5 | `statefulset` and `daemonset` were exportable and unrun | **Resolved**: "Only the deployment kind is exported", a typed refusal for the two others. Decision 13 |
| m6 | The baseline forbids "redundancy" in any output | **Prepared, not decided**: the delta `specs/graph-analytics/spec.md`, with the full text; the rename is decision 3 |
| m7 | R50 listed two unrun parts | **Resolved**: seven |
| m8 | Five risks to record | **Recorded**: R54 to R58. For R54 the source was read during the resolution: the fault calls the pod delete API |
| m9 | A harness script could start an experiment on the current context | **Resolved in the text**: "Harness acts on its own kind cluster only", in the verification of tasks 3.2, 3.10 and 6.1 |
| m10 | `bd ready` offered work before the gate | **Resolved**: 1.1 is "Gate 3, for the operator"; every other slice waits for it. `bd ready` holds `tgt-xp-1.1` and its slice |
| m11 | Task 6.4 declared the capability shipped before the only run on a real cluster | **Resolved**: until 6.6 the texts say "exported, run once on kind; not yet run by the operator" |
| m12 | Scope the brief did not ask for | **Recorded for the operator, specs unchanged**: decision 16 |

**The resolutions were not re-reviewed by a second independent pass.** They are the work of
one author, in one session, and they are larger than a correction of wording: the layout of a
package, the dependency graph of the plan, eleven requirements added, one baseline delta prepared, and others reworded.
The requirement names changed with them: the tasks cite the new names, and nobody but the
author checked that every scenario still has a task.

## 5. Critical path

After M7, the longest chain of blockers has 23 tasks:

1.1 → 1.11 → 1.2 → 1.3 → 1.4 → 1.5 → 1.6 → 3.4 → 3.5 → 4.2 → 4.3 → 4.6 → 5.2 → 5.4 → 5.5 → 5.6
→ 5.7 → 5.8 → 5.9 → 6.2 → 6.4 → 6.5 → 6.6.

It is counted in tasks: no task is estimated in time. 1.7 can stand for 1.6 on it. The first
and the last are the operator's: Gate 3 and the experiment gate.

| Runs beside the path | From when |
|---|---|
| 3.1 vendoring, 3.2 the Litmus harness on kind, 3.3 the confirmation on kind | the gate. 3.3 is third in its chain; 3.4, the first code that reads what it confirms, is eighth |
| 2.1 the catalog fixtures | 1.11 |
| 1.7, then 1.8 the schema file and 1.9 `proposal validate` | 1.5 |
| 5.1 the OpenAPI splice (R50) | 1.8: ninth in its chain; the first route, 5.2, is thirteenth |
| 2.2 to 2.6, generation | 1.6 and 2.1 |
| 3.6 to 3.10, refusals, the package, golden files, offline validation, the dry run | 3.4 |
| 4.1, 4.4, 4.5, 4.7 | 3.3 and 1.5; 2.3 for 4.5 |
| 5.3 the draft route, 5.10 the read-only mount | 5.1 and 2.6; 5.2 |
| 6.1 the full run on kind, 6.3 the tutorial | 3.10 and 4.3; 2.6, 3.8 and 4.6 |
| 1.10, 2.7, 3.11, 4.8, 5.11, the documentation of each slice | the code of the slice; all before 6.5 |

Tasks that share the Rust workspace are still done one at a time. The plan is
[`tasks.md`](../../../openspec/changes/experiment-proposals/tasks.md); the blockers are in
`scripts/beads-from-tasks.py`.

## 6. What will not be built

In this change, whatever the gate decides on section 1
([`proposal.md`](../../../openspec/changes/experiment-proposals/proposal.md), "Not built"):

- Any control that applies, starts, schedules, stops or approves, in the command line, the
  service or the plugin. TARGET holds no credential of a cluster.
- Write routes, a store of proposals in the service, a recorded or enforced approval.
- Any fault but pod deletion: no network latency, packet loss, CPU or memory stress, and no
  field for them.
- The dependent-tolerance hypothesis.
- ChaosCenter mode; a second platform or a second export; an abstraction over platforms.
- Bulk generation: a draft is computed for one target, on request.
- Drafts for edges, cycles, multi-provider APIs and Resources that declare no workload.
- Headers, tokens or secrets in a probe; a ServiceAccount, Role or RoleBinding in a package.
- `annotationCheck`, or any claim that a workload owner agreed.
- An archive built by the service.
- Promotion of workload hints into `content` of the snapshot (decision 10).
- A third view, or a list of every stored proposal, in the plugin.
- Any effect of a result on a label, a rank, a dimension or the dossier.
- Any way of syncing a proposals directory into the pod (decision 9).
- A check of the cluster a package is applied to, of the replica count, or of which pod was
  deleted (R47, R51, R52).

## Verified

Run on 2026-12-30 in a cloud session, on the tree of this packet, which is not committed.

| Command | Last line |
|---|---|
| `openspec validate --all --strict` | `Totals: 9 passed, 0 failed (9 items)` |
| `mise run check-docs` | `check-docs: 118 pages, front matter, sections and nav all consistent` |
| `mise run docs-build` | `INFO    -  Documentation built in 2.69 seconds`, strict, no warning of a link or an anchor |
| `mise run lint-scripts` | `pins_test: ok` |
| `mise run check` | exit 0: commits, front matter, shellcheck, format, clippy, the Rust and the plugin tests. The resolutions touch no production code |
| `scripts/beads-from-tasks.py experiment-proposals` | `tgt-xp-6.6`: the 60 beads written again from the plan |
| `bd dep cycles` | `✓ No dependency cycles detected` |
| `bd stats` | 109 issues: 60 open, 58 blocked, 49 closed, 2 ready |
| `bd ready` | `tgt-xp-1` (the slice) and `tgt-xp-1.1`, Gate 3, for the operator |
| `mise run install`, then `python3 -I scripts/count-workload-hints.py` twice on a temporary catalog of 19 entities with nine label selectors of every shape | 3 `one key=value`, 2 `several`, 2 `set-based or other`, 2 `blank`, as written in the catalog; the two outputs byte-identical; no annotation value in the output |
| the blockers of every `tgt-xp` bead in `.beads/issues.jsonl` compared with `PLANS` of the script | 60 beads, 0 differences |

## Not verified

- **Nothing of the design is built.** No requirement of the change was ever met by code, and
  no scenario was ever run.
- **The count of hints on the real catalog**: not shared. The script ran on catalogs written
  for its test only.
- **The resolutions of this review**, by anyone but their author. Still so after the outcome:
  the gate was answered without a second independent pass.
- **The recording of the outcome**, on 2026-12-30: the edits to the specs, the design, the
  plan, the ADRs and the build brief are the work of one author and were reviewed by nobody.
- Read, not run: `statefulset` and `daemonset`; the selection rules and the union of a
  selector's parts; how a percent rounds; `SEQUENCE: serial`; the verdict `Error`; a `Fail`
  with every probe passed; `experimentImage`; `POD_TERMINATION_ORDER: "random"`; the pod
  delete API against a PodDisruptionBudget.
- Ran, output not kept, and not run again: the 13 server-side dry runs; the waiting engine;
  `labelMatchMode` and `initialDelaySeconds` refused; the experiment log of the run with
  `annotationCheck`.
- Never run: the probe pair as exported; the splice into the OpenAPI document and the plugin
  types; the move of canonical JSON in the root workspace; the CRD conversion for the
  `jsonschema` crate; a download in a browser; a GitOps controller; a proposals directory in
  the container; two engines on one selector.
- The fixed tunables as a set: each value is the default of the fault's code, and no engine
  was run with exactly these.
- The Mermaid diagrams of architecture §12: built into the site, not looked at in a browser.
- CI on this head: nothing was pushed, and no workflow ran on it.
