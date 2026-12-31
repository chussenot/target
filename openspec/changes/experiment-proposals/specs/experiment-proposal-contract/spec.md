## Purpose

Define the experiment proposal: a standalone, versioned document that holds everything needed to render and check a Litmus package without the snapshot, the graph or the dossier, with its identity, its digest, the source of each fact it states, the rules that make it valid and complete, its published schema, and the directory where stored proposals live.

Conventions used by the scenarios: proposal files are the fixtures of the set `proposals`, defined in the design of this change. `complete` is the draft of `component:default/hub-selector` under `potential-spof` on the catalog fixture `workload-hints`, completed by hand; every other file of the set is `complete` with the one difference its name states. Drafts and their sources are owned by `proposal-generation`, the package by `litmus-export`, results and the computed status by `execution-results`.

## ADDED Requirements

### Requirement: Proposal document sections
A proposal SHALL be one document with `apiVersion` `target.internal/v1alpha1`, `kind` `ResilienceExperimentProposal`, `id`, a title, a description, optional owner and team, and the sections `origin`, `hypothesis`, `workload`, `fault`, `validation`, `safety`, `executionRequirements` and `resolution`. An unknown field at any depth, another `apiVersion` or another `kind` MUST make the document invalid, with the path of the offending field.

#### Scenario: The complete fixture is valid
- **WHEN** `target proposal validate` reads `complete`
- **THEN** the document is valid and the output names its `id` and its digest

#### Scenario: Unknown field
- **WHEN** `target proposal validate` reads `invalid/unknown-field`, which adds `workload.replicas`
- **THEN** the document is invalid and the reason names `workload.replicas`

#### Scenario: Unknown field inside a fault
- **WHEN** a proposal holds `fault.targetPods`
- **THEN** the document is invalid, whatever the kind of the fault

### Requirement: YAML and JSON are one document
A proposal SHALL be readable from YAML and from JSON, and both forms of one document SHALL be the same proposal: same validity, same completeness, same digest. A comment, the order of keys or the quoting style in a YAML file MUST NOT change the digest. A file that holds several YAML documents, an alias expansion beyond the reader's limits or a size beyond the bound of the directory MUST be refused as unreadable.

#### Scenario: Same proposal in two forms
- **WHEN** `target proposal validate` reads `complete` and `complete-json`
- **THEN** both are valid and complete and print the same `id` and the same digest

#### Scenario: Comment and key order
- **GIVEN** a copy of `complete` with its sections in another order and a comment on every line
- **WHEN** it is validated
- **THEN** its digest is the digest of `complete`

### Requirement: No status, time, credential or float
A proposal SHALL hold no lifecycle status, no approval record, no wall-clock time, no secret, token, password or HTTP header, and no floating-point number: durations are whole seconds, shares whole percents, counts integers, and a betweenness copied from a label is decimal text. A document that carries one of these MUST be invalid.

#### Scenario: Status field
- **WHEN** `invalid/status-field`, which adds `status: approved` at the top level, is validated
- **THEN** the document is invalid and the reason names `status`

#### Scenario: Float duration
- **WHEN** `invalid/float-duration`, whose `fault.durationSeconds` is `30.5`, is validated
- **THEN** the document is invalid and the reason names `fault.durationSeconds`

#### Scenario: Header on a probe
- **WHEN** `invalid/probe-header`, whose probe carries `headers` with an `Authorization` entry, is validated
- **THEN** the document is invalid, and no output prints the value of the header

### Requirement: Deterministic proposal id
The `id` SHALL follow from the origin's target ref, the label id, the hypothesis kind and the fault kind alone: `tgt-`, a slug of at most 20 characters from the target's name, `-`, and 10 hexadecimal characters of a SHA-256 over those four values. It SHALL be a DNS-1123 label of at most 35 characters and SHALL NOT depend on a snapshot, a threshold, the evidence or the environment. Validation MUST recompute it and refuse a document whose `id` differs.

#### Scenario: Id of the complete fixture
- **WHEN** `complete` is validated
- **THEN** its `id` starts with `tgt-hub-selector-`, ends with 10 hexadecimal characters and has at most 35 characters

#### Scenario: Same id on another snapshot
- **WHEN** a draft for `hub-selector` under `potential-spof` is produced on `workload-hints` and on `workload-hints-changed`
- **THEN** the two drafts carry the same `id` and different `origin.snapshotId`

#### Scenario: Id that does not follow from the origin
- **WHEN** `invalid/wrong-id`, whose `id` was edited by hand, is validated
- **THEN** the document is invalid and the reason gives the `id` that follows from its origin

#### Scenario: Long or unusual target name
- **WHEN** a proposal has for target a component named with 60 characters, upper case and underscores
- **THEN** its `id` is a DNS-1123 label of at most 35 characters, and two such names that differ only after the twentieth character give two different ids

### Requirement: Digest of the whole document
The digest of a proposal SHALL be the SHA-256, in lower-case hexadecimal, of the canonical JSON of the whole parsed document, `id` and `resolution` included. It is the version of the proposal: any change of content, a title included, MUST give another digest, and a draft has one too. The digest SHALL NOT be stored in the document.

#### Scenario: A change of title is a new version
- **WHEN** `complete` and `complete-retitled` are validated
- **THEN** they print the same `id` and different digests

#### Scenario: Digest printed, not stored
- **WHEN** `complete` is validated
- **THEN** the output prints a digest of 64 hexadecimal characters, and the file holds no field for it

### Requirement: Resolution section and the four sources
The `resolution` section SHALL hold exactly one entry for each fact about the world: the environment, the namespace, the workload kind, the selector, the service account and the URL of each probe. An entry names the path of its field, its source (`declared`, `supplied`, `inferred` or `missing`), the rule id and the evidence when a rule produced it, and for `inferred` the suggestion. With `inferred` or `missing` the field itself MUST be absent: a guess never sits among the plain values.

#### Scenario: Entries of the complete fixture
- **WHEN** `complete` is read
- **THEN** `resolution` holds six entries: the selector and the namespace `declared`, each with its rule id, its annotation key and the annotation text; the environment, the workload kind, the service account and the probe URL `supplied`

#### Scenario: A guess stays out of the values
- **WHEN** `one-inferred` is read
- **THEN** `workload.selector` is absent, and its entry holds source `inferred`, the rule id `backstage-kubernetes/entity-name`, the reasoning and the suggestion

#### Scenario: Fault and timings have no entry
- **WHEN** `complete` is read
- **THEN** no entry of `resolution` names a field of `fault` or a timing of a probe

### Requirement: Resolution consistency
Validation SHALL hold the plain values and `resolution` together and refuse, each with a reason that names the field: a value with no entry; an entry whose field does not exist in the contract; a value present under `inferred` or `missing`; a field absent under `declared` or `supplied`; a `declared` value that does not follow from its rule and its evidence; two entries for one field.

#### Scenario: Value under an inferred entry
- **WHEN** `invalid/value-under-inferred`, which writes `workload.selector` and leaves its entry `inferred`, is validated
- **THEN** the document is invalid and the reason names `workload.selector` and the source `inferred`

#### Scenario: Value without an entry
- **WHEN** `invalid/value-without-entry`, which writes `workload.namespace` and has no entry for it, is validated
- **THEN** the document is invalid and the reason names `workload.namespace`

#### Scenario: Declared value edited by hand
- **WHEN** `invalid/declared-not-following`, whose `workload.namespace` is `shop-eu` while its entry is `declared` with the annotation text `shop`, is validated
- **THEN** the document is invalid and the reason says the value does not follow from its evidence

#### Scenario: Entry for a field that does not exist
- **WHEN** `invalid/entry-without-field`, whose `resolution` names `workload.cluster`, is validated
- **THEN** the document is invalid and the reason names `workload.cluster`

### Requirement: Completeness is a function of the document
A valid proposal SHALL be `complete` when every entry of `resolution` is `declared` or `supplied`, it holds at least one probe, and its environment is one of its own `safety.allowedEnvironments`; otherwise it is `incomplete`, with one reason per defect, each naming the field. Completeness MUST be computed from the document alone, and an incomplete proposal is a valid document, not an error. One `inferred` or `missing` entry MUST be enough to make a proposal incomplete.

#### Scenario: Complete fixture
- **WHEN** `complete` is validated
- **THEN** it is reported `complete` with no reason

#### Scenario: Draft as generated
- **WHEN** `draft-as-generated` is validated
- **THEN** it is valid and `incomplete`, with one reason for each of the environment, the workload kind, the service account and the probe URL, each with source `missing`

#### Scenario: One inferred field
- **WHEN** `one-inferred` is validated
- **THEN** it is `incomplete` with exactly one reason, which names `workload.selector` and the source `inferred`

#### Scenario: Environment outside the proposal's own list
- **WHEN** `environment-unlisted`, whose environment is `prd-eu` while `safety.allowedEnvironments` holds `kind-test` only, is validated
- **THEN** it is `incomplete` and the reason names `workload.environment` and the list

#### Scenario: Any defect makes it incomplete
- **WHEN** any single entry of `complete` is set to `inferred` or `missing` and its value removed
- **THEN** the document is `incomplete`

### Requirement: Hypothesis section
The `hypothesis` section SHALL hold a kind, a statement, the expected behaviour, the observations that would support it and those that would contradict it. The only kind is `replica-tolerance`: the target keeps answering while one of its pods, or a stated share below all, is deleted. Another kind MUST make the document invalid. The text of a proposal MUST NOT say that an outcome proves anything.

#### Scenario: Kind of the complete fixture
- **WHEN** `complete` is read
- **THEN** `hypothesis.kind` is `replica-tolerance`, and `hypothesis.supportedBy` and `hypothesis.contradictedBy` each hold at least one observation

#### Scenario: Dependent tolerance is not a kind
- **WHEN** a copy of `complete` with `hypothesis.kind` set to `dependent-tolerance` is validated
- **THEN** the document is invalid and the reason names `hypothesis.kind`

### Requirement: Pod deletion fault parameters
The `fault` section SHALL have the single kind `pod-delete`, with a scope that is either one pod or a whole percent from 1 to 99 of the selected pods, a duration from 10 to 600 whole seconds, and an interval from 10 seconds up to the duration. It holds no termination parameter: a deletion is never forced. A value outside these ranges, or a parameter the section lacks, MUST make the document invalid. A fault kind other than `pod-delete` MUST be reported as a fault that is not supported.

#### Scenario: Parameters of the complete fixture
- **WHEN** `complete` is read
- **THEN** the fault is `pod-delete` on one pod, for 30 seconds, every 10 seconds, and the section holds no other parameter

#### Scenario: Forced termination cannot be asked for
- **WHEN** a copy of `complete` that adds `fault.termination: forced` is validated
- **THEN** the document is invalid, and the reason names `fault.termination` as a parameter the section does not define

#### Scenario: Every pod
- **WHEN** `invalid/share-100`, whose scope is 100 percent, is validated
- **THEN** the document is invalid and the reason says a share must stay below all pods

#### Scenario: More rounds than the bound allows
- **WHEN** `invalid/duration-over-bound`, whose duration is 3600 seconds, and `invalid/interval-under-bound`, whose interval is 1 second, are validated
- **THEN** each is invalid, and the reason names the field and the bound, and says it is a safety bound: the two together allow at most 60 rounds of deletion in one run

#### Scenario: Another fault
- **WHEN** `fault-unknown`, whose fault kind is `network-latency`, is validated
- **THEN** the document is invalid and the reason says the fault `network-latency` is not supported, and names `pod-delete` as the only one

### Requirement: Probe rules
Each probe of `validation` SHALL name the entity it observes, a URL, the expected HTTP status, and a timeout, an interval and a number of attempts as whole numbers. The method is always `GET`. Validation MUST refuse a URL whose scheme is not `http` or `https`, that holds user information, a query or a fragment, or that contains `{{`; a method other than `GET`; and any header. The section SHALL also hold the recovery observation: the whole seconds within which the pods must be running again.

#### Scenario: Probe of the complete fixture
- **WHEN** `complete` is read
- **THEN** its one probe observes `component:default/hub-selector`, at `http://hub-selector.shop.svc.cluster.local:8080/health`, and expects status 200

#### Scenario: User information in the URL
- **WHEN** `invalid/probe-userinfo`, whose URL is `http://user:secret@hub-selector.shop.svc/health`, is validated
- **THEN** the document is invalid, the reason names the probe, and no output prints `secret`

#### Scenario: Query in the URL
- **WHEN** `invalid/probe-query`, whose URL is `http://hub-selector.shop.svc/health?token=secret`, is validated
- **THEN** the document is invalid, the reason names the probe, and no output prints `secret`

#### Scenario: Template in the URL
- **WHEN** `invalid/probe-template`, whose URL contains `{{ .Values.host }}`, is validated
- **THEN** the document is invalid and the reason names the probe and `{{`

#### Scenario: Other method or scheme
- **WHEN** `invalid/probe-post`, whose probe asks for `POST`, and `invalid/probe-ftp`, whose URL starts with `ftp://`, are validated
- **THEN** each is invalid, with the method and the scheme named

### Requirement: Safety and execution requirements are declarations
The `safety` section SHALL hold `approvalRequired`, the allowed environments, the abort conditions, the constraints and the permissions the executor's account needs; `executionRequirements` SHALL hold the Litmus version and mode and what the cluster must already have. They are declarations for whoever executes: no output of TARGET MUST say that a proposal was approved, and nothing in TARGET records or enforces an approval.

#### Scenario: Approval is declared, not recorded
- **WHEN** `complete`, whose `safety.approvalRequired` is `true`, is validated and its status is computed
- **THEN** no output contains the word "approved", and the output of `validate` says that TARGET records no approval

#### Scenario: Requirements of the complete fixture
- **WHEN** `complete` is read
- **THEN** `executionRequirements` names Litmus `3.33.0` in operator mode, and `safety.allowedEnvironments` holds `kind-test`

### Requirement: Published JSON Schema equals the contract
A JSON Schema of the proposal, generated from the contract, SHALL be committed, and the verification suite MUST fail when the committed file differs from the one the contract generates. Every document validation refuses for its shape, its types, its ranges or an unknown field MUST also be refused by a JSON Schema validator reading the committed file.

#### Scenario: Committed file is current
- **WHEN** the verification suite generates the schema and compares it with the committed file
- **THEN** they are byte-identical, and the suite fails once a field of the contract is added, removed or renamed without the file being regenerated

#### Scenario: Schema refuses what validation refuses
- **WHEN** `invalid/unknown-field`, `invalid/status-field`, `invalid/float-duration`, `invalid/share-100` and `invalid/probe-header` are given to a JSON Schema validator with the committed file
- **THEN** each is refused, and `complete` and `draft-as-generated` are accepted

### Requirement: Proposal validate command
`target proposal validate <file>` SHALL read one file and print whether it is valid, its `id`, its digest and whether it is `complete` or `incomplete` with each reason, as text or with `--format json`. It SHALL exit `0` for a valid document, complete or not, and `1` for a file that is unreadable or invalid, with its reasons. It reads no snapshot, no directory and no clock, writes nothing, and the same file gives the same output bytes.

#### Scenario: Valid and incomplete
- **WHEN** `target proposal validate` reads `draft-as-generated`
- **THEN** the exit status is `0` and the output says `incomplete` and lists the reasons

#### Scenario: Invalid
- **WHEN** `target proposal validate` reads `invalid/unknown-field`
- **THEN** the exit status is `1`, standard error holds one line starting with `error:`, and the reasons name the field

#### Scenario: No data directory
- **GIVEN** a machine with no data directory and no snapshot
- **WHEN** `target proposal validate` reads `complete` twice
- **THEN** both runs exit `0` with byte-identical output

### Requirement: At most a hundred reasons for one file
A file SHALL be given at most 100 reasons, in the order they are found, and at most 10 where a proposals directory is listed. When it has more defects, one last entry that names no field MUST say so; reading and judging the file stop there. The work a file costs SHALL grow with its size and not with the square of it. A file with 100 defects or fewer is given every one.

#### Scenario: A hundred defects, and one more
- **WHEN** a copy of `complete` with 100 unknown fields, and one with 101, are validated
- **THEN** the first is given 100 reasons, the second the same 100 and one entry that says there are more defects than are listed

#### Scenario: Directory of files with thousands of defects
- **WHEN** a proposals directory holds 30 files of 27,000 bytes, each a list of empty probes, and its status is asked
- **THEN** each is listed with 11 entries, the last of which says that there are more, and the answer is shorter than 100,000 bytes

#### Scenario: Another fault with a hundred parameters
- **WHEN** a copy of `complete` whose fault is `network-latency` holds 100 parameters the contract does not define, or 5,000, and is validated
- **THEN** it is given one reason, which names `fault.kind`

### Requirement: Short reasons
A reason SHALL repeat at most 64 characters of any text of the document, on one line and in at most 256 bytes once escaped, and at most 10 items of a list of it, followed by how many more there are. The length of a reason MUST NOT grow with the size of the file.

#### Scenario: Long list of environments
- **WHEN** a copy of `environment-unlisted` allows 10,000 environments of 100 characters each, and is validated
- **THEN** its reason names the first 10, each cut at 64 characters, and says that 9,990 more are allowed

#### Scenario: Text that grows when it is escaped
- **WHEN** a copy of `complete` holds an unknown field of 61 combining accents, each written as an escape
- **THEN** the reason shows whole escapes only, in at most 256 bytes, and says that the text was cut

### Requirement: At most twenty probes
The `validation` section SHALL hold at most 20 probes. A proposal with more MUST be invalid, the reason naming `validation.probes` and the bound, and the published JSON Schema refuses it too. Each probe becomes two of Litmus, checked against one target through the whole run.

#### Scenario: Twenty probes, and one more
- **WHEN** a copy of `complete` with 20 probes, and one with 21, each with its own name and entry, are validated
- **THEN** the first is valid, and the second is invalid with one reason, which names `validation.probes` and the bound of 20

### Requirement: Stored proposals directory
Stored proposals SHALL be the `.yaml` and `.json` files directly in a proposals directory, with their result files beside them. The files are untrusted input: a file that cannot be read or is invalid MUST be listed with its reason and never served as a proposal; two files with one `id` MUST both be listed as duplicates and neither served; at most 1,000 files of at most 262,144 bytes each are read, and the excess is listed. No command but `result attach` and no route writes in that directory.

#### Scenario: Directory with a broken file
- **WHEN** the directory `stored`, which holds `complete`, `one-inferred`, two result files and `broken.yaml`, is read
- **THEN** two proposals are listed, and `broken.yaml` is listed apart with the reason it could not be read

#### Scenario: Two files, one id
- **WHEN** the directory `stored-duplicate`, which holds `complete` and `complete-retitled`, is read
- **THEN** no proposal is listed, and both files are listed as duplicates of one `id`

#### Scenario: Oversized file
- **WHEN** a directory holds a proposal file of 300,000 bytes
- **THEN** the file is listed as too large and is not parsed

#### Scenario: Directory left as it was
- **GIVEN** the directory `stored` with the modification time and the bytes of every file recorded
- **WHEN** it is read by `target proposal status` and by the service through every proposal route
- **THEN** no file was created, changed or removed

### Requirement: Bounded listing of unread files
The reasons of the files listed as unread SHALL take at most 1 MiB for one directory, fields and messages together. The first file whose reasons do not fit in what is left, and every file after it in the order of names, MUST be listed with one fixed reason in place of its own. A directory whose reasons fit is listed with all of them.

#### Scenario: Reasons that would fill the answer
- **WHEN** a directory holds 1,000 files of 16,000 bytes, each with 129 unknown fields of combining accents, and its status is asked
- **THEN** every file is listed, those after the first 1 MiB of reasons with one fixed reason, and the answer is shorter than 2,500,000 bytes

### Requirement: Bounded work for one directory
At most 16 MiB of file content SHALL be read for one proposals directory, whole files in the order of their names. The first file that does not fit in what is left, and every file after it, MUST be listed as unread with a fixed reason and not opened. At most 1,000 files left aside for this bound or for the number of files are listed by name; one more entry then says how many come after it. A directory within the bounds is read as without them.

#### Scenario: Directory at the bound, and beyond it
- **WHEN** a directory holds 64 files of 262,144 bytes, and then one more file named after them
- **THEN** the 64 are read, and the last one is listed as unread with the reason that names the bound of 16 MiB

#### Scenario: Small file after the bound
- **WHEN** a file that does not fit is followed, in the order of names, by a valid proposal that would
- **THEN** both are listed as unread, and the same directory gives the same lists each time

#### Scenario: Directory of very many files
- **WHEN** a directory holds 2,500 files, and its status is asked
- **THEN** the first 1,000 are read, the next 1,000 are listed by name, and one more entry says that 499 others come after it
