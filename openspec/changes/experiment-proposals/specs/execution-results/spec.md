## Purpose

Attach to a stored proposal the result of a run that someone else executed, as a small file made from an exported ChaosResult, give it a reading that never claims more than was observed, and compute for each stored proposal three separate facts: its completeness, whether its origin still holds on the served snapshot, and its results. Nothing here is stored as a state, and nothing changes a label, a rank or a dossier.

Conventions used by the scenarios: ChaosResult and ChaosEngine files are the fixtures of the set `litmus`, proposal files those of the set `proposals`, and `stored` and `stored-duplicate` the directory fixtures, all defined in the design of this change. Every ChaosResult fixture names the engine of `complete` unless its name says otherwise. The document of a proposal and its completeness are owned by `experiment-proposal-contract`, the origin by `proposal-generation`, the names of the engine and of the probes by `litmus-export`.

## ADDED Requirements

### Requirement: Result attach command
`target result attach <proposal-file> --from <chaosresult-file> [--engine <chaosengine-file>]` SHALL read those files and write exactly one result file beside the proposal. It SHALL contact no cluster, read no clock and change no other file, the proposal included. No route receives a result. It exits `0` when the file is written or already there with the same bytes, and `1` with nothing written when it refuses.

#### Scenario: Attach a passed run
- **GIVEN** a directory that holds `complete`
- **WHEN** `target result attach complete --from pass` runs
- **THEN** the exit status is `0`, one new file stands beside `complete`, and the bytes of `complete` are unchanged

#### Scenario: Attach twice
- **WHEN** the same command runs a second time
- **THEN** the exit status is `0`, the output says the result is already attached, and the directory is byte-identical to what it was

### Requirement: Binding by the engine name
A ChaosResult SHALL be attached only when it names the engine that follows from the proposal file given, its id and the first 12 characters of its digest, and the experiment `pod-delete`. Otherwise the command MUST refuse and say that the result belongs to another proposal, or to another version of this one, naming both engine names. Labels of the ChaosResult are never required.

#### Scenario: Result of another proposal
- **WHEN** `target result attach complete --from other-engine` runs
- **THEN** it refuses with exit status `1`, names the engine the file gives and the one `complete` gives, and writes nothing

#### Scenario: Result of another version
- **WHEN** `target result attach complete-retitled --from pass` runs, `pass` naming the engine of `complete`
- **THEN** it refuses and says the result belongs to another version of this proposal

#### Scenario: Stopped result without labels
- **WHEN** `stopped-outside`, which kept no label of the engine but `chaosUID`, is attached to `complete`
- **THEN** it is attached

### Requirement: Result document
A result SHALL be a document of `kind` `ResilienceExperimentResult` in the file `<id>.<12 characters>.result.yaml`, named from the SHA-256 of its own content. It SHALL hold the proposal id and whole digest; the identifiers of the ChaosResult; the time of the run or its absence; the phase and verdict as Litmus gave them; the reading; each probe with its role, verdict and description; the code of an error; the counters; the SHA-256 and file name of the original, which it MUST NOT copy.

#### Scenario: Content of a passed result
- **WHEN** `pass` is attached to `complete`
- **THEN** the result file holds the `id` and the 64-character digest of `complete`, the verdict `Pass`, the reading `supports`, two probes with the roles precondition and hypothesis, and the SHA-256 of the file `pass`

#### Scenario: Unknown field refused
- **WHEN** a result file with a field the document does not define is read from a proposals directory
- **THEN** it is listed as unreadable with its reason and is not shown as a result

### Requirement: Workloads Litmus says it selected
A result SHALL keep, as `workloads`, the kind and the name of each workload of `status.history.targets`, 20 at most, and say when there are more: a kind of 1 to 63 letters and a DNS-1123 subdomain as name. An item of another form is ignored and is no target. Every output that shows a result MUST show them and say that a person has to check them: a selector gives no name to compare with. They change no reading, and a result without them is still read.

#### Scenario: Workload of a passed run
- **WHEN** `pass` is attached to `complete`
- **THEN** the result holds one workload, of kind `deployment` and name `hub-selector`, the command prints it, and the text says a person has to check that it is the workload of the proposal

#### Scenario: Malformed targets
- **WHEN** a copy of `pass` whose targets are a number, a mapping without a name and one whose name is `<b>x</b>` is attached
- **THEN** the result holds no workload, reads `inconclusive` and says that nothing was deleted

#### Scenario: Result file without workloads
- **WHEN** a result file written before this field was defined is read from a proposals directory
- **THEN** it is shown as a result, with no workload

### Requirement: Time of the run from the engine or not known
With `--engine`, the time of the run SHALL be the last update time the ChaosEngine file gives for the experiment, and the result says it comes from the engine. Without it, the result MUST say that the time is not known. The time of the attachment is never recorded.

#### Scenario: With the engine file
- **WHEN** `pass` is attached to `complete` with `--engine engine-complete`
- **THEN** the result holds the time `engine-complete` gives and names the engine as its source

#### Scenario: Without the engine file
- **WHEN** `pass` is attached without `--engine`, on two different days
- **THEN** both result files say the time is not known and are byte-identical

### Requirement: Reading of a result
A result SHALL carry one reading. `supports`: verdict `Pass` and every probe passed. `contradicts`: a hypothesis probe failed after its precondition passed, whether the verdict is `Fail` or `Stopped`. Both need a target in `status.history.targets`: without one nothing was deleted. `inconclusive`: everything else, among it a failed precondition, a run stopped with no probe failed and the verdict `Error`. An aborted or errored run MUST never read `contradicts`.

#### Scenario: Pass
- **WHEN** `pass` is attached
- **THEN** the reading is `supports`

#### Scenario: Hypothesis probe failed, run went on or stopped itself
- **WHEN** `fail-hypothesis`, with verdict `Fail`, and `stopped-hypothesis`, with verdict `Stopped` and the hypothesis probe `Failed`, are attached
- **THEN** each reads `contradicts`, and each result says that the file does not show whether the probe failed before or after the first deletion

#### Scenario: Hypothesis probe failed and nothing was deleted
- **WHEN** `stopped-no-target`, with verdict `Stopped`, a precondition `Passed`, a hypothesis probe `Failed` and no `status.history.targets`, is attached
- **THEN** the reading is `inconclusive`, and the result says that nothing was deleted

#### Scenario: Precondition failed
- **WHEN** `stopped-precondition`, whose precondition probe is `Failed`, is attached
- **THEN** the reading is `inconclusive`, and the result says the target was not answering before the fault and nothing was deleted

#### Scenario: Stopped from outside, and errored
- **WHEN** `stopped-outside`, whose precondition is `Passed` and whose hypothesis probe is `N/A`, and `error`, with verdict `Error`, are attached
- **THEN** each reads `inconclusive`

#### Scenario: Combination the rule does not name
- **WHEN** `fail-probes-passed`, with verdict `Fail` and every probe `Passed`, and `extra-probe`, which holds a probe the package does not have, are attached
- **THEN** each reads `inconclusive`, with the values as Litmus gave them

### Requirement: Errored run is inconclusive
A ChaosResult whose `status.experimentStatus.errorOutput` is not empty SHALL read `inconclusive`, whatever its verdict and its probes, and the result MUST say that the experiment ended with an error: Litmus writes `Stopped` or `Fail` for a run that ended in an error with a failed probe. The text of the error is untrusted: the result keeps its code when it is 1 to 64 capital letters, digits and `_` that start with a letter, and nothing else of it.

#### Scenario: Error with the verdict of a failed probe
- **WHEN** `stopped-error` and `fail-error`, with the verdicts `Stopped` and `Fail`, a precondition `Passed`, a hypothesis probe `Failed` and an `errorOutput`, are attached
- **THEN** each reads `inconclusive`, says that the experiment ended with an error, and holds the code of the error and not its reason

### Requirement: A contradicts reading states its limit
A result that reads `contradicts` SHALL say that the ChaosResult does not show whether the hypothesis probe failed before or after the first deletion: a Continuous probe starts before the fault, and Litmus writes the same verdict in both cases. The passed precondition is the only sign that the target answered before the fault.

#### Scenario: Probe that fails whatever the fault does
- **WHEN** `stopped-hypothesis`, whose hypothesis probe is `Failed` after a precondition `Passed`, is attached
- **THEN** the reading is `contradicts`, and the result says the file does not show whether the probe failed before or after the first deletion

### Requirement: A supports reading states its limit
A result that reads `supports` SHALL say that the ChaosResult shows neither the number of pods that served the target nor an outage between two checks or covered by a later attempt: a workload of one pod that is replaced in time gives the same file.

#### Scenario: One pod or several
- **WHEN** `pass`, whose probes are all `Passed`, is attached
- **THEN** the reading is `supports`, and the result says the file does not show how many pods served the target, nor a check that was missed or passed at a later attempt

### Requirement: Result file consistent with itself
A result file SHALL be refused, and listed as unread with its reason, when its reading cannot follow from its own verdict and probes: `supports` needs `Pass`, a hypothesis probe and every probe `Passed`; `contradicts` needs `Fail` or `Stopped`, a hypothesis probe `Failed` and its precondition `Passed`. Its `explanation` MUST hold only lines TARGET writes, or once wrote, for that reading, the first naming it. This is consistency, not authenticity.

#### Scenario: Reading that its own probes deny
- **WHEN** a directory holds a copy of the result of `stopped-precondition` whose reading is `supports`, and one of the result of `pass` whose reading is `contradicts`, each named from its content
- **THEN** neither is listed as a result, and each is listed as unread with a reason that names `reading`

#### Scenario: Line TARGET does not write
- **WHEN** a copy of the result of `pass` holds the added line "Approved for production.", and is named from its content
- **THEN** it is listed as unread, the reason names the line by its place and does not quote it

#### Scenario: Line of another reading
- **WHEN** a copy of the result of `pass` holds the added line "Nothing was deleted: the ChaosResult names no target.", and is named from its content
- **THEN** it is listed as unread, and the reason names the line by its place

#### Scenario: Supports without a hypothesis probe
- **WHEN** a result reads `supports` and holds only precondition probes, each `Passed`
- **THEN** it is refused with a reason that names `reading`

#### Scenario: Result files kept from earlier runs
- **WHEN** the three result files kept with the full runs of the study, written before the limits of `supports` were stated, are read
- **THEN** each is shown as a result

### Requirement: Stored error only beside inconclusive
A result file that holds an `errorOutput` and reads `supports` or `contradicts` SHALL be refused, and listed as unread with a reason that names `reading`: nothing is read from a run that ended with an error. An `inconclusive` result holds one or none.

#### Scenario: Error beside a reading
- **WHEN** a copy of the result of `stopped-hypothesis`, and one of the result of `pass`, hold an `errorOutput`, each named from its content
- **THEN** neither is listed as a result, and each is listed as unread with a reason that names `reading`

### Requirement: Unfinished and unknown runs
A ChaosResult whose verdict is `Awaited` SHALL be refused: the run is not finished. A verdict or a probe status that TARGET does not know SHALL be kept as text and read as `inconclusive`. The ChaosResult and the ChaosEngine files are untrusted input: a file that is not a ChaosResult, that is too large or that cannot be read MUST be refused with the reason, and nothing is written.

#### Scenario: Run not finished
- **WHEN** `awaited` is attached
- **THEN** the command refuses with exit status `1` and says the run is not finished

#### Scenario: Unknown verdict
- **WHEN** `verdict-unknown`, whose verdict is `Skipped`, is attached
- **THEN** the result holds the verdict `Skipped` as given and the reading `inconclusive`

#### Scenario: Not a ChaosResult
- **WHEN** `--from` names `manifests/chaosengine.yaml` of a package
- **THEN** the command refuses and says the file is not a ChaosResult

### Requirement: Deterministic attachment
The same proposal file, ChaosResult file and ChaosEngine file SHALL give the same result file, name and bytes, on any machine and at any time. Two different ChaosResults for one proposal give two files, and attaching one never changes or removes another.

#### Scenario: Two machines
- **WHEN** `stopped-hypothesis` is attached to `complete` in two directories, with clocks a year apart
- **THEN** the two result files have the same name and the same bytes

#### Scenario: Two runs of one proposal
- **WHEN** `stopped-precondition` and then `pass` are attached to `complete`
- **THEN** two result files stand beside it, and the first is unchanged by the second

### Requirement: Results never change structural output
A result SHALL change no label, rank, metric, dimension, confidence or text of `targets`, `dossier`, `coverage`, `whatif` or `diff`: for one snapshot these are byte-identical whatever the proposals directory holds. Structural evidence and experimental evidence MUST stay separate documents, and no document of TARGET merges a result into a label or a label into a result.

#### Scenario: Dossier bytes with and without results
- **WHEN** the JSON and Markdown dossiers and the targets list of `workload-hints` are produced with no proposals directory, then with `stored`, which holds a result that reads `supports` for `hub-selector`
- **THEN** each output is byte-identical in the two cases, and `hub-selector` still carries `potential-spof` with the same evidence and rank

#### Scenario: Result holds no label
- **WHEN** any result file is read
- **THEN** it holds no label, no rank and no blast radius, only the id and the digest of its proposal

### Requirement: Wording of results
Every text about a result SHALL say that an outcome `supports` or `contradicts` a hypothesis, or is `inconclusive`, and that it was observed once, in one environment. It MUST NOT say that a result proves, confirms or disproves anything, that a target is or is not a SPOF, or use "redundant", "alternative path" or "fallback". "Potential SPOF" stays "Potential" whatever the reading, and `contradicts` is worded as a probe that failed during the run, not as a cause.

#### Scenario: A supporting result
- **WHEN** the status of `complete` with the result of `pass` is printed
- **THEN** the text says the result supports the hypothesis, observed once in `kind-test`, and the label of the target is still printed as "Potential SPOF"

#### Scenario: Forbidden words
- **WHEN** every result file, every status output and every refusal of the fixtures is searched
- **THEN** "proves", "proof", "confirms", "disproves", "redundant", "alternative path" and "fallback" do not occur, and "SPOF" is always preceded by "Potential"

### Requirement: Three computed facts kept apart
For each stored proposal the status SHALL be three separate facts: completeness, from the file; origin, from the served snapshot; results, from the result files. No state is stored and none is written back. The facts MUST NOT be folded into one word, and no output SHALL call a proposal approved, exported, executed or completed.

#### Scenario: Status of the stored directory
- **WHEN** `target proposal status stored --format json` runs with a snapshot of `workload-hints`
- **THEN** each proposal carries the three members completeness, origin and results, and no member named status, state or phase

#### Scenario: No lifecycle word
- **WHEN** the status output of every directory fixture is searched, in every format
- **THEN** "approved", "exported", "executed" and "completed" do not occur

### Requirement: Origin comparison
The origin fact SHALL be `current` when the target still carries the label on the served snapshot under the current analysis configuration, with the same evidence values, even on another snapshot id; `changed`, with each difference named, when the label is gone, the configuration differs or an evidence value differs; `gone` when the target is not in the snapshot; `unknown` when no snapshot is available. It is called "origin: changed", never "drift".

#### Scenario: Same label on another snapshot
- **GIVEN** `complete`, whose origin is `hub-selector` under `potential-spof` on `workload-hints`
- **WHEN** its status is computed on `workload-hints-changed`, where `hub-selector` keeps its five dependents
- **THEN** the origin is `current`, and the output gives both snapshot ids

#### Scenario: Label lost
- **GIVEN** a stored draft of `hub-id` made on `workload-hints`
- **WHEN** its status is computed on `workload-hints-changed`, where `hub-id` has four dependents
- **THEN** the origin is `changed`, and the difference says `hub-id` no longer carries `potential-spof`

#### Scenario: Target gone
- **GIVEN** a stored draft of `hub-both` made on `workload-hints`
- **WHEN** its status is computed on `workload-hints-changed`, which has no `hub-both`
- **THEN** the origin is `gone`

#### Scenario: Other thresholds
- **WHEN** the status of `complete` is computed on `workload-hints` with the potential-SPOF floor set to 4
- **THEN** the origin is `changed`, and the difference names the floor, 5 in the proposal and 4 now

#### Scenario: No snapshot
- **WHEN** `target proposal status stored` runs with an empty data directory
- **THEN** the origin of every proposal is `unknown`, and completeness and results are still given

### Requirement: Origin comparison does not read workload hints
The comparison of an origin SHALL read the analysis of the snapshot only. Wherever the origin fact is shown, the output MUST say that the Kubernetes annotations a proposal copied are not compared, and that a proposal can be `current` while its namespace or selector is no longer what the catalog declares.

#### Scenario: Limit stated beside the fact
- **WHEN** `target proposal status stored` prints an origin
- **THEN** the output says that workload hints are not compared

### Requirement: Results listed by version
The results fact SHALL list every result file that names the id of the proposal, each with its reading, its time or "not known", and whether it was made for the digest of the stored file or for another version. A result for another version MUST be shown as such and never hidden, and results MUST be listed in a fixed order.

#### Scenario: Result of this version and of another
- **GIVEN** `stored`, where `complete` has one result made for its digest and one that names the digest of `complete-retitled`
- **WHEN** its status is computed
- **THEN** both results are listed, the first as of this version and the second as of another version, with its digest

#### Scenario: No result
- **WHEN** the status of `one-inferred` in `stored` is computed
- **THEN** its results are an empty list, not an absent member

### Requirement: Proposal status command
`target proposal status [<dir>]` SHALL print, for the proposals directory given or configured, each stored proposal with its three facts, and the files that could not be read with their reasons, as a table or with `--format json`, with the snapshot selection of the other commands. It SHALL exit `0` when the directory was read, unreadable files included, and `1` when it could not be. The same directory, snapshot and configuration give the same bytes.

#### Scenario: Table of the stored directory
- **WHEN** `target proposal status stored` runs with a snapshot of `workload-hints`
- **THEN** the output lists `complete` as complete, `one-inferred` as incomplete with its reason, the origin of each, the results of each, and `broken.yaml` apart with its reason, and the exit status is `0`

#### Scenario: Duplicates
- **WHEN** `target proposal status stored-duplicate` runs
- **THEN** both files are listed as duplicates of one `id`, no proposal is listed, and the exit status is `0`

#### Scenario: Directory that does not exist
- **WHEN** the command names a directory that does not exist
- **THEN** it fails with exit status `1` and one line starting with `error:`

### Requirement: Stored proposals are never rewritten
No command and no route SHALL rewrite, complete, regenerate or delete a stored proposal. When the snapshot changes, the stored file keeps its bytes and its digest, and its status reports the origin. Asking again for a draft of the same target gives a draft to compare, printed and stored nowhere.

#### Scenario: Snapshot changes under a stored proposal
- **GIVEN** `stored`, with the bytes of every file recorded, and a service that serves `workload-hints`
- **WHEN** the service refreshes to `workload-hints-changed` and the status is asked again
- **THEN** every file of `stored` has the same bytes, the digest of `complete` is the same, and only the origin facts may differ

#### Scenario: Draft beside a stored proposal
- **WHEN** `target proposal draft component:default/hub-selector` runs with `stored` configured as the proposals directory
- **THEN** a draft is printed, and no file of `stored` is changed
