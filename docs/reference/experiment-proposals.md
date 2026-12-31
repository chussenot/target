---
title: Experiment proposals
description: The proposal document, its sections, which labels give a draft and what a draft holds, the four sources of a fact, the bounds of each value, what makes a document invalid or incomplete, what its JSON Schema cannot say, what an exported package holds, what its validation cannot catch, the result of a run and how it is read, and the three facts of a stored proposal.
audience: users, contributors
status: active
updated: 2026-12-31
---

# Experiment proposals

An experiment proposal is one file: the hypothesis about one target, the fault that would test
it, the probes that observe it and its safety conditions. `target` prints the draft of one, with
[`target proposal draft`](cli.md#target-proposal-draft), checks one, with
[`target proposal validate`](cli.md#target-proposal-validate), and renders a complete one as files
for Litmus, with [`target proposal export`](cli.md#target-proposal-export). It runs none. When somebody
else ran one, [`target result attach`](cli.md#target-result-attach) keeps what the run gave, and
[`target proposal status`](cli.md#target-proposal-status) says where each stored proposal stands. The
path from a target to a complete proposal:
[Complete a draft and store it](../how-to/complete-a-draft-and-store-it.md); from there to a package:
[Export a proposal and hand over the package](../how-to/export-a-proposal.md); from a run to a result:
[Attach the result of a run](../how-to/attach-a-result.md).

A complete example: [`complete.yaml`](../../fixtures/proposals/complete.yaml). The JSON Schema:
[`resilience-experiment-proposal.schema.json`](../../schemas/resilience-experiment-proposal.schema.json),
with a description of every field. Why the document is as it is:
[ADR 0026](../explanation/decisions/0026-contract-identity-and-resolution-section.md),
[ADR 0019](../explanation/decisions/0019-rust-types-are-the-schema.md).

## The document

`apiVersion` is `target.internal/v1alpha1` and `kind` is `ResilienceExperimentProposal`. YAML and
JSON are two forms of one document: same verdict, same digest.

| Section | Holds |
|---|---|
| top level | `id`, `title`, `description`, and optionally `owner` and `team` |
| `origin` | the label the proposal comes from: snapshot id, tool version, analysis configuration, target ref, label id, the evidence of the label, and the dossier. A betweenness is decimal text |
| `hypothesis` | `kind`, always `replica-tolerance`; the statement; the expected behaviour; `supportedBy` and `contradictedBy`, each with at least one observation |
| `workload` | what a person says runs the target: `environment`, `namespace`, `kind` (`deployment`, `statefulset` or `daemonset`), `selector`, `serviceAccount`. A fact that is not known is absent |
| `fault` | `kind`, always `pod-delete`; the scope; the duration and the interval |
| `validation` | the probes, and `recovery.withinSeconds`, the time within which the pods must be running again |
| `safety` | `approvalRequired`, `allowedEnvironments`, `abortConditions`, `constraints`, `permissions`. Declarations for whoever runs the experiment: TARGET records no approval and enforces nothing |
| `executionRequirements` | the version and the mode of Litmus, and what the cluster must already have |
| `resolution` | where each fact about the world comes from |

There is no field for a status, an approval, a time, a credential or an HTTP header, and no
floating-point number.

**The id** is `tgt-<slug of the target's name>-<10 hexadecimal characters>`. It follows from the
target ref, the label, the hypothesis kind and the fault kind, and from nothing else: the same
question has the same id on every snapshot.

**The digest** is the SHA-256 of the canonical JSON of the whole document: any change of content
gives another one, and a comment, the order of the keys or the quoting gives the same one. It is
printed and never stored in the file.

## The four sources

`resolution` holds exactly one entry for each of `workload.environment`, `workload.namespace`,
`workload.kind`, `workload.selector`, `workload.serviceAccount` and the URL of each probe, by
path: `validation.probes[0].url`.

| Source | Means | The value |
|---|---|---|
| `declared` | read from an annotation of the catalog entity, by the rule the entry names | present, and it follows from the annotation in the entry |
| `supplied` | written by a person | present |
| `inferred` | a guess: the entry may hold a `suggestion` | absent |
| `missing` | nothing is known | absent |

To complete a fact, write its value and set its entry to `supplied`.

The rules that can declare a fact:

| Rule | Annotation | Declares |
|---|---|---|
| `backstage-kubernetes/label-selector` | `backstage.io/kubernetes-label-selector` | `workload.selector`, the text as written |
| `backstage-kubernetes/id` | `backstage.io/kubernetes-id` | `workload.selector`, as `backstage.io/kubernetes-id=<text>` |
| `backstage-kubernetes/namespace` | `backstage.io/kubernetes-namespace` | `workload.namespace`, the text as written |

The fault and the timings have no entry: they are no facts about the world.

## Drafts

A draft is a valid, incomplete proposal, made on request for one target from its
[dossier](output-documents.md#dossier) and from the annotations the snapshot keeps. TARGET stores
none and asks no cluster. The same snapshot, configuration, label and tool version give the same
bytes. What to make of one:
[How to read what TARGET says](../explanation/reading-the-output.md#a-draft-of-an-experiment-proposal).

### Which labels give a draft

| Target | Label | Answer |
|---|---|---|
| Component | `potential-spof`, `fan-in-hub`, `transit-point` | a draft |
| Resource that declares a selector | `potential-spof`, `fan-in-hub`, `transit-point` | a draft |
| Resource that declares a selector | `shared-resource` | refused, `label-not-supported` |
| Resource that declares none | any of these four | refused, `resource-without-hints`: nothing says it runs as pods |
| API with one declared provider | `shared-api` | a draft on the provider: its workload, its hints, its answers |
| API with several declared providers | `shared-api` | refused, `multi-provider-api`: the catalog does not say whether one of them suffices |
| API with none | `shared-api` | refused, `api-without-provider` |
| API | `potential-spof`, `fan-in-hub`, `transit-point` | refused, `label-not-supported` |
| any | `cycle-member` | refused, `cycle-member` |
| any | `fan-out-hub`, `cluster-coupling` | refused, `label-not-supported` |
| any | one the target does not carry | refused, `label-not-carried` |
| a target without a label | | refused, `no-label` |
| a dependency edge | any | refused, `edge-target`: it needs a network fault, which is not built |

Without a label asked, the draft is for the first the target carries, in the order of the table.
When the target carries none that gives a draft, the refusal is about a label it does carry. The
`description` of a draft names the label chosen and the others that give one. A label depends on the
[thresholds](labels.md), so a target can have a draft under one configuration and none under another.

### What a draft holds

The rest is the origin and the owner, copied from the dossier, the workload facts below, and fixed
sentences.

| Field | Value |
|---|---|
| `hypothesis.kind` | `replica-tolerance`: the entity keeps answering while one of its pods is deleted |
| `fault` | `pod-delete` on `one-pod`, `durationSeconds` 30, `intervalSeconds` 10 |
| `validation.probes` | one, a `GET` on the entity: `expectedStatus` 200, `timeoutSeconds` 2, `intervalSeconds` 2, `attempts` 1, no `url`. With one attempt, a check that got no answer is not hidden by the next ([ADR 0027](../explanation/decisions/0027-http-probes-get-only.md)) |
| `validation.recovery.withinSeconds` | 180 |
| `safety` | `approvalRequired: true`, `allowedEnvironments: []` |
| `executionRequirements` | Litmus 3.33.0, operator mode |

The numbers are defaults to edit, not measurements.

### Where the workload facts come from

| Fact | Read from | Source | Rule |
|---|---|---|---|
| `workload.selector` | `backstage.io/kubernetes-label-selector` | `declared` | `backstage-kubernetes/label-selector` |
| | else `backstage.io/kubernetes-id` | `declared` | `backstage-kubernetes/id` |
| | else the name of the entity, as a `suggestion` | `inferred` | `backstage-kubernetes/entity-name` |
| `workload.namespace` | `backstage.io/kubernetes-namespace`, else nothing | `declared`, else `missing` | `backstage-kubernetes/namespace` |
| `workload.environment` | nothing. The text of `backstage.io/kubernetes-cluster` is shown as evidence | `missing` | `backstage-kubernetes/cluster-not-environment`, when there is one |
| `workload.kind`, `workload.serviceAccount` | nothing | `missing` | |
| `validation.probes[0].url` | nothing. `pathCandidates` lists the declared `GET` paths without a path parameter, of the OpenAPI definitions the entity alone provides | `missing` | |

Their limits:

- An empty annotation counts as absent. A selector Kubernetes cannot read is `missing`, with its
  text and the reason.
- A set-based selector, or one with several requirements, is `declared`, and its entry says that the
  Litmus export refuses it.
- **A hint is as old as the first ingest of the snapshot.** The annotations are not part of the
  snapshot id: a catalog where only an annotation changed gives the same snapshot, and the draft
  keeps the old text. The JSON output has the time, `snapshot.firstIngestedAt`.
- A snapshot made from a canonical graph file holds no annotation: nothing is `declared`.
- `declared` says what the catalog holds, not what runs in a cluster. A person checks it.
- A path candidate has no host, and nothing says it is a health check. A probe sends no header, so
  an endpoint that needs a token cannot be probed.

## Bounds

The document has no default: every field below must be written, but the URL, absent until someone
supplies it.

| Field | Takes |
|---|---|
| `fault.scope` | `kind: one-pod`, or `kind: percent` with `percent` from 1 to 99: a share stays below all pods |
| `fault.durationSeconds` | 10 to 600 |
| `fault.intervalSeconds` | 10 to the duration. With the bounds of the duration, at most 60 rounds of deletion in one run |
| `validation.probes` | at most 20 |
| `validation.probes[].method` | `GET` |
| `validation.probes[].url` | `http` or `https`, with a host; no user information, no query, no fragment, no `{{` |
| `validation.probes[].expectedStatus` | 100 to 599 |
| `validation.probes[].timeoutSeconds`, `intervalSeconds` | 1 to 65535 |
| `validation.probes[].attempts` | 1 to 255 |
| `validation.recovery.withinSeconds` | 1 to 65535 |
| a count of `origin` | 0 to 9007199254740991 |
| the file | 262,144 bytes |

## Invalid

A document is invalid when a field is unknown, missing or of another type, at any depth, when a
value is outside its bounds, when the id does not follow from the origin, or when the values and
`resolution` disagree: a value with no entry or two, an entry for something that is not a fact, a
value under `inferred` or `missing`, none under `declared` or `supplied`, or a `declared` value
that does not follow from its annotation.

Also refused, though they may look harmless:

- `null`, or a key with nothing after it: leave an unknown field out;
- a key written twice. In YAML the whole file is then unreadable;
- a list where the contract has a mapping, even with the right values in the right order;
- `30.0` or `3e1` for a whole number, and `30` without quotes for text;
- an empty `supportedBy` or `contradictedBy`;
- two probes with one name, and more than 20 probes;
- a URL without a host, and an empty query or fragment (`http://host/?`);
- a status outside 100 to 599, and a time or a number of attempts of zero.

At most 100 reasons are given, and one last entry says when there are more: the defects of the shape
in the order of the file, then the rules the document breaks. A rule is judged when every value it reads could be read, so correcting the
shape can bring another reason. When the kind of the fault is not known, nothing else is said of
the fault. A reason never quotes a URL nor a value of the wrong type. A text of
the document is cut in it at 64 characters, and at 256 bytes once escaped.

A secret in the path of a probe URL cannot be recognised, and is not refused: do not write one there.

A file is unreadable when it is not one YAML or JSON document in UTF-8, when it holds several
YAML documents, or when it goes beyond the limits of the reader: its size, 64 levels, 100
anchors, 100 aliases, 10,000 replayed nodes.

## Incomplete

A valid proposal is `complete` when every entry of `resolution` is `declared` or `supplied`,
there is at least one probe, and `workload.environment` is in `safety.allowedEnvironments`.
Otherwise it is `incomplete`, with one reason for each defect. An incomplete proposal is a valid
document: a draft normally is one.

## What the JSON Schema does not say

A document the schema refuses is invalid. The reverse does not hold. The schema accepts, and
`target proposal validate` refuses:

- an id that does not follow from the origin;
- values and `resolution` that disagree;
- two probes with one name;
- an interval longer than the duration, up to 600 seconds;
- `30.0` for a whole number, which JSON Schema takes for an integer;
- what a reader has already lost when the schema sees the document: a key written twice in JSON,
  and the limits on the file.

Whether a proposal is complete is not in the schema either.

## The package

What [`target proposal export`](cli.md#target-proposal-export) writes for a complete proposal: a
directory of four files, for Litmus 3.33.0 in operator mode.

| File | Is |
|---|---|
| `README.md` | for the person who runs it: the environment, what a run can delete, what the cluster must already have, the commands that apply, start, stop and export the result, those that follow the log and the status of the run, and the clean-up |
| `package.json` | the [manifest](output-documents.md#package-manifest): what the package was made from, and the hash of the three other files |
| `manifests/chaosengine.yaml` | the experiment, generated, always with `engineState: stop` |
| `manifests/chaosexperiment-pod-delete.yaml` | the fault file Litmus publishes, byte for byte, the same in every package. It names no namespace |

The engine is named `<id>-<first 12 characters of the digest>`. Another version of the proposal gives
another engine. For each probe of the proposal it holds two: one checked once before the fault, one
checked until the deleted pods run again. Both stop the experiment when they fail.

A golden package: [`fixtures/proposals/complete/golden/`](../../fixtures/proposals/complete/golden/README.md).

### What the cluster must already have

The package holds none of it, and TARGET checks none of it:

- the CRDs of Litmus 3.33.0, and its operator watching the namespace of the workload;
- the service account the proposal names, in that namespace, with the permissions Litmus documents
  for pod deletion. The README lists them; TARGET creates none;
- a registry the nodes can pull the images of Litmus from;
- a network path from the pods of the namespace to each probe URL.

### What a package does not say

- **Which cluster it is for.** The environment is a name compared with two lists, that of the
  proposal and that of whoever exports. TARGET cannot tell where the package is applied.
- **That anybody agreed.** TARGET records no approval, and Litmus 3.33.0 has no opt-in of the
  workload: any pod the selector matches, in a namespace where the service account may delete pods,
  can be deleted.
- **How many replicas run.** With one, "one pod" is every pod. The README gives the command that lists
  the pods, before the one that starts, and says not to start with fewer than two ready.

Why the engine is stopped and what it does not protect from:
[ADR 0023](../explanation/decisions/0023-inert-export-without-owner-opt-in.md). Why operator mode:
[ADR 0022](../explanation/decisions/0022-operator-mode-litmus-3-33.md).

## What the validation of a package cannot catch

`mise run check` validates the two manifests of every golden package
([`fixtures/proposals/`](../../fixtures/proposals/README.md)) against the schemas of the CRDs
published for Litmus 3.33.0, offline, and refuses an unknown field wherever a schema is closed. That
finds a wrong type, a number written without quotes, a value outside an enumeration and a malformed
probe.

The schemas are open in places. There, Litmus and this validation accept any field:

- directly under `spec` of a ChaosEngine: a misspelt `engineState`, or a field Litmus no longer has;
- directly under `spec.experiments[].spec.components` of a ChaosEngine;
- directly under `spec.definition` of a ChaosExperiment.

A schema says nothing either of:

- the names and the values of the tunables of the fault: `value` takes any text;
- `metadata`, which the API server judges: the test holds it to the fields a package writes;
- what the cluster has: the namespace, the service account, the operator, the images.

What keeps an unknown field out of an engine is the adapter, whose types have no place for one. That
a package works is shown by a run and by nothing else.

## The proposals directory

The `.yaml` and `.json` files directly in one directory: proposals under any name, and result files
beside them, whose names end in `.result.yaml`. Its subdirectories and every other file are not looked
at. TARGET reads it, and only `target result attach` writes in it. `target serve` reads it too, and never
writes: [Bring a proposals directory to the service](../how-to/bring-a-proposals-directory-to-the-service.md).

The files are untrusted. Each of these is listed with its reason and is neither a proposal nor a result:

- a file that is unreadable or [invalid](#invalid), or larger than 262,144 bytes;
- every file after the first 1,000, in the order of their names;
- the first file that does not fit in the 16 MiB read for one directory, in the same order, and every
  file after it, whatever its size. An ordinary directory is far below: 180 proposals with a result each
  are about 1 MiB;
- a link that leads out of the directory;
- a result whose name does not follow from what it holds: it was edited or renamed;
- a result whose reading cannot follow from its own verdict and probes, that reads `supports` or
  `contradicts` beside an `errorOutput`, or whose explanation holds a line
  that TARGET does not write for that reading. A file that agrees with itself is read, whoever wrote it.

Of the files these two bounds leave aside, 1,000 are listed by name, then one entry that says how many
come after it.

A file is listed with at most 10 reasons, then an entry that says when it has more; `target proposal
validate` gives up to 100. The reasons of all the files together take at most 1 MiB: from the first file
whose reasons do not fit, one fixed reason stands for those of each.

Two proposals with one id are listed as duplicates, and neither as a proposal: one directory holds one
version of a proposal.

## The three facts

What [`target proposal status`](cli.md#target-proposal-status) computes for each stored proposal, each
time it is asked. Nothing is stored, and there is no word for the three together.

| Fact | Values | Read from |
|---|---|---|
| completeness | `complete`, or `incomplete` with [each reason](#incomplete) | the file |
| origin | `current`, `changed`, `gone` or `unknown` | the origin in the file, against the snapshot and the analysis configuration asked |
| results | every result file that names the id, of this version or of another | the result files |

The origin:

| Value | When |
|---|---|
| `current` | the target carries the label, with the same evidence, under the same configuration. The snapshot may be another one: both ids are shown |
| `changed` | the label is gone, a threshold or an excluded type differs, or a value of the evidence differs. Each difference is named |
| `gone` | the target is not in the snapshot |
| `unknown` | nothing was ingested |

Two limits:

- **Workload hints are not compared.** A proposal can be `current` while its namespace or its selector is
  no longer what the catalog declares.
- **`changed` can be about the rest of the catalog.** The evidence of `fan-in-hub` and `transit-point`
  holds the rank of the target and the size of the population. One component added anywhere changes the
  second, and the origin reads `changed`. The differences show it: only `origin.evidence.rank` or
  `origin.evidence.population` is named, and for a `transit-point` the normalized
  `origin.evidence.betweenness` too. The evidence of `potential-spof` and `shared-api` holds neither
  ([R60](../explanation/risks.md)).

## Results

A result is one file, `<id>.<12 characters>.result.yaml`, written beside the proposal by
[`target result attach`](cli.md#target-result-attach) from the ChaosResult of a run. The 12 characters
are the start of the SHA-256 of its own content, so two different runs give two files. Its fields:

| Field | Holds |
|---|---|
| `apiVersion`, `kind` | `target.internal/v1alpha1`, `ResilienceExperimentResult` |
| `proposalId`, `proposalDigest` | the id and the whole digest of the version that was run |
| `reading`, `explanation` | the reading below, and the sentences that say why, with its limits |
| `verdict`, `phase` | as Litmus gave them |
| `time` | `kind: chaosEngine` with `at`, the last update time the ChaosEngine gives for the experiment, or `kind: notKnown`. The ChaosResult holds no time, and the time of the attachment is never recorded |
| `workloads` | the kind and the name of each workload Litmus says it selected (`status.history.targets`), 20 at most. A person has to check that they are the one of the proposal: its selector gives no name to compare with, and no reading depends on it. An item that is not 1 to 63 letters and a DNS-1123 subdomain is ignored. Absent when none is named, and in an older file |
| `probes` | each with its `name`, its `role` (`precondition`, `hypothesis` or `unknown`), its `verdict` and its `description`, without the URLs |
| `errorOutput` | there when the experiment ended with an error: the `errorCode`, when it is one. The reason Litmus gives is a text of the cluster and is not copied; an older file can hold it |
| `counters` | the runs that passed, failed and were stopped. Litmus adds them up over the runs of one engine |
| `chaosResult` | the name, the namespace and the uid of the ChaosResult, and the uid of the engine and the name of the job when they are there |
| `original` | the name and the SHA-256 of the exported file, which is not copied |

It holds no label, no rank and no blast radius, and a field the document does not define makes it
unreadable. An example:
[the result of `pass`](../../fixtures/litmus/results/pass/tgt-hub-selector-97126965a5.ca051a205c4e.result.yaml).

### How a run is read

The first row that applies:

| The ChaosResult | Reading |
|---|---|
| the verdict is `Awaited` | refused: the run is not finished |
| its `errorOutput` is not empty | `inconclusive`: the experiment failed, not the hypothesis, whatever the verdict. Litmus writes `Stopped` or `Fail` for a run that ended in an error with a failed probe |
| a verdict or a probe status that TARGET does not know, or probes that are not those of the package | `inconclusive`, with the values as given |
| the verdict is `Error` | `inconclusive`: the experiment failed, not the hypothesis |
| a precondition is `Failed` | `inconclusive`: the target was not answering before the fault |
| it names no target | `inconclusive`: nothing was deleted |
| `Pass`, and every probe is `Passed` | `supports` |
| `Fail` or `Stopped`, and a hypothesis probe is `Failed` after its precondition `Passed` | `contradicts` |
| `Stopped`, and no probe is `Failed` | `inconclusive`: the run was stopped from outside |
| anything else | `inconclusive`, with the values as given |

### What a reading does not say

- Every reading is of what was observed once, in one environment.
- `supports` does not say that the target is no SPOF: the label stays "Potential SPOF".
- `supports` is about continuity of service, not about a second pod. The ChaosResult shows neither how
  many pods served the target nor an outage between two checks or covered by a later attempt: a workload
  of one pod that is replaced in time gives the same file ([R61](../explanation/risks.md)).
- `contradicts` does not say that the deletion caused the failure. The ChaosResult does not show whether
  the hypothesis probe failed before or after the first deletion: that probe starts before the fault, and
  Litmus writes the same verdict in both cases. The passed precondition is the only sign that the target
  answered before ([R53](../explanation/risks.md)).
- No reading changes a label, a rank, a metric or a dossier. Structural evidence is declared, and a
  result is observed: they stay two documents.
- TARGET cannot tell an exported ChaosResult from one written by hand.

Why: [ADR 0025](../explanation/decisions/0025-results-come-in-by-file.md).
