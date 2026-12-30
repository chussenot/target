## Purpose

Render a complete experiment proposal into a Litmus package, a set of files for operator mode of the pinned Litmus version that a person applies and starts elsewhere, or refuse with a typed reason and write nothing. The export reads the proposal and the export configuration and nothing else, and TARGET applies, starts and stops nothing.

Conventions used by the scenarios: proposal files are the fixtures of the set `proposals` defined in the design of this change, and `complete` is the one `experiment-proposal-contract` describes. "The pinned Litmus" is 3.33.0, API version `litmuschaos.io/v1alpha1`. Validity and completeness are owned by `experiment-proposal-contract`; the reading of what a run produced by `execution-results`. Unless a scenario says otherwise, the export runs with `--allow-environment kind-test`.

## ADDED Requirements

### Requirement: Export command and input
`target proposal export <file> --to litmus -o <dir>` SHALL read one proposal file and the export configuration, the environments allowed by `--allow-environment` or `TARGET_ALLOWED_ENVIRONMENTS`, and write a package into `<dir>`. It SHALL read no snapshot, no data directory, no catalog, no cluster and no clock. `litmus` is the only value of `--to`. A `<dir>` that exists and is not empty MUST fail and stay unchanged.

#### Scenario: Export of the complete fixture
- **GIVEN** a machine with no data directory and no cluster configuration
- **WHEN** `target proposal export complete --to litmus -o out --allow-environment kind-test` runs
- **THEN** the exit status is `0` and `out` holds the four files of a package

#### Scenario: Another platform
- **WHEN** the command runs with `--to chaos-mesh`
- **THEN** it fails as a command line that cannot be read, with exit status `2`, and writes nothing

#### Scenario: Output directory in use
- **WHEN** the command runs with `-o` naming a directory that already holds a file
- **THEN** it fails with exit status `1`, and the directory holds the same file and nothing else

### Requirement: Package files and manifest
A package SHALL be exactly four files: `chaosengine.yaml`, `chaosexperiment-pod-delete.yaml`, `README.md` and `package.json`. `package.json` is a document of `apiVersion` `target.internal/v1alpha1` and `kind` `LitmusPackage` that holds the proposal id and digest, the tool version, the Litmus version and mode, and for each of the three other files its name and SHA-256. A package holds nothing a cluster must already have.

#### Scenario: Files of the package
- **WHEN** `complete` is exported
- **THEN** the directory holds the four files and no other, and `package.json` names the `id` and the digest that `target proposal validate` prints for `complete`, the tool version and Litmus `3.33.0`

#### Scenario: Hashes match the files
- **WHEN** the SHA-256 of each of the three other files is computed
- **THEN** each equals the hash `package.json` gives for it

### Requirement: Upstream fault file carried unmodified
`chaosexperiment-pod-delete.yaml` SHALL be the pod-delete fault file that Litmus 3.33.0 publishes, byte for byte, the same in every package. `package.json` SHALL give its source and its SHA-256, and the verification suite MUST fail when the bytes carried differ from the recorded hash.

#### Scenario: Same bytes in every package
- **WHEN** `complete` and `complete-retitled` are exported
- **THEN** the two `chaosexperiment-pod-delete.yaml` files are byte-identical, and their SHA-256 is `f9c236981d17c1ad90a15031e9021b0748fa2b8f97697074eaed4e725f0a54f0`

#### Scenario: Vendored bytes changed
- **WHEN** one byte of the vendored fault file is changed
- **THEN** the verification suite fails and names the file and the two hashes

### Requirement: Typed export refusals that write nothing
The export SHALL refuse, with a stable reason id and the reason in words: `invalid` (the file is not a valid proposal), `incomplete`, `unsupported-fault`, `unsupported-parameter`, `environment-not-allowed` and `litmus-version-mismatch`. A refusal MUST write no file and create no directory, exits `1`, and never leaves a partial package: a package appears whole or not at all, even when the export is interrupted.

#### Scenario: Incomplete proposal
- **WHEN** `draft-as-generated` is exported to a directory that does not exist
- **THEN** the exit status is `1`, standard error names the reason `incomplete` and each missing field, and the directory does not exist afterwards

#### Scenario: One inferred field
- **WHEN** `one-inferred` is exported, then its selector is supplied in the file and it is exported again
- **THEN** the first export is refused with `incomplete`, naming `workload.selector`, and writes nothing; the second writes a package

#### Scenario: Unsupported fault
- **WHEN** `fault-unknown` is exported
- **THEN** it is refused with `unsupported-fault`, naming `network-latency`, and nothing is written

#### Scenario: Version mismatch
- **WHEN** `litmus-other-version`, which asks for Litmus `3.32.0`, is exported
- **THEN** it is refused with `litmus-version-mismatch`, naming `3.32.0` and `3.33.0`, and nothing is written

#### Scenario: Invalid file
- **WHEN** `invalid/unknown-field` is exported
- **THEN** it is refused with `invalid` and the reasons of validation, and nothing is written

#### Scenario: Every incomplete proposal refuses
- **WHEN** any entry of `complete` is set to `inferred` or `missing`, in any combination, and the result is exported
- **THEN** the export is refused with `incomplete` and no file is written

### Requirement: Inert engine
The ChaosEngine of a package SHALL always carry `engineState: stop`, so that applying the package starts no experiment and deletes no pod. No option, proposal field or route SHALL produce an engine in another state, and TARGET offers nothing that changes that state on a cluster.

#### Scenario: Stopped engine
- **WHEN** `complete` is exported
- **THEN** `chaosengine.yaml` holds `engineState: stop`

#### Scenario: No way to export an active engine
- **WHEN** the options of `target proposal export` and the fields of the contract are listed
- **THEN** none sets the state of the engine

### Requirement: Workload coordinates and single-requirement selector
The engine SHALL always write the three coordinates of the workload: the namespace, the selector and the kind, one of `deployment`, `statefulset` and `daemonset`. The selector MUST be exactly one equality requirement, `key=value`; a proposal whose selector holds several requirements or a set-based form is refused with `unsupported-parameter`. The engine and the fault file are namespaced resources of that one namespace, and no cluster-scoped resource is emitted.

#### Scenario: Coordinates of the complete fixture
- **WHEN** `complete` is exported
- **THEN** the engine names the namespace `shop`, the selector `app=hub-selector` and the kind `deployment`, and its own namespace is `shop`

#### Scenario: Selector with two requirements
- **WHEN** `selector-multi`, whose selector is `app=hub-multi,tier=web`, is exported
- **THEN** it is refused with `unsupported-parameter`, the text says Litmus would select the pods that match either requirement, and nothing is written

#### Scenario: Set-based selector
- **WHEN** `selector-set-based`, whose selector is `app in (hub-set, hub-set-canary)`, is exported
- **THEN** it is refused with `unsupported-parameter` and nothing is written

### Requirement: Fault tunables written out as quoted strings
The engine SHALL write every tunable that decides what is deleted, how and for how long, each as a quoted string, leaving none to a default of the fault: duration, interval, forced or not, share of pods, sequence, ramp time, randomness off, termination order, health check on, status check timeouts and clean-up policy. It MUST NOT write `TARGET_PODS`, `NODE_LABEL`, `annotationCheck`, `labelMatchMode`, or any field on which the published CRD files of 3.33.0 differ.

#### Scenario: Tunables of the complete fixture
- **WHEN** `complete` is exported
- **THEN** the engine holds `TOTAL_CHAOS_DURATION` `"30"`, `CHAOS_INTERVAL` `"10"`, `FORCE` `"false"`, `PODS_AFFECTED_PERC` `"0"`, `RANDOMNESS` `"false"` and `DEFAULT_HEALTH_CHECK` `"true"`, with `SEQUENCE`, `RAMP_TIME` and `POD_TERMINATION_ORDER` present

#### Scenario: Strings stay strings for another reader
- **WHEN** `chaosengine.yaml` is read by a YAML reader other than the one that wrote it
- **THEN** every value of the fault's environment, every response code and every probe timing is read as a string, not as a number or a boolean

#### Scenario: Fields never written
- **WHEN** the golden engine of every exportable fixture is searched
- **THEN** `TARGET_PODS`, `NODE_LABEL`, `annotationCheck`, `labelMatchMode`, `initialDelaySeconds`, `sloProbe` and `evaluationTimeout` do not occur

### Requirement: Probe pair per proposal probe
For each probe of the proposal the engine SHALL hold two HTTP probes on the same URL, in this order: `pre-<name>`, checked once before the fault, and `hyp-<name>`, checked continuously through the fault and the recovery, both stopping the experiment on failure. Each uses `GET`, compares the response code for equality with the expected status, and verifies TLS certificates. No probe carries a header, a secret reference or a command.

#### Scenario: Probes of the complete fixture
- **WHEN** `complete`, which has one probe, is exported
- **THEN** the engine holds two probes, the first of mode `SOT` and the second of mode `Continuous`, both with `stopOnFailure: true`, the URL of the proposal and the response code `"200"`

#### Scenario: Nothing but HTTP GET
- **WHEN** the golden engine of every exportable fixture is searched
- **THEN** no probe is of another type than HTTP, none has a method other than `get`, and the words `headers`, `secret` and `token` do not occur

### Requirement: Two environment allow-lists
The export SHALL require the environment of the proposal to be in the allow-list of whoever exports, which is empty by default; otherwise it refuses with `environment-not-allowed`. The proposal's own list is checked by completeness. An environment name is compared as text, exactly: TARGET does not guess which environment is production.

#### Scenario: Default list is empty
- **WHEN** `complete` is exported without `--allow-environment` and with `TARGET_ALLOWED_ENVIRONMENTS` unset
- **THEN** it is refused with `environment-not-allowed`, the text names `kind-test` and says the list is empty, and nothing is written

#### Scenario: Environment off the list
- **WHEN** `complete` is exported with `--allow-environment staging`
- **THEN** it is refused with `environment-not-allowed` and nothing is written

#### Scenario: Environment on the list
- **WHEN** `complete` is exported with `--allow-environment kind-test`
- **THEN** a package is written

### Requirement: No permission and no credential in a package
The engine SHALL name the service account of the proposal and nothing more: a package MUST hold no ServiceAccount, Role, RoleBinding, ClusterRole or Secret, and no token, password or header. The permissions the account needs are listed in the README as what Litmus documents for pod deletion, as text.

#### Scenario: Service account referenced
- **WHEN** `complete` is exported
- **THEN** the engine names the service account `litmus-runner`, and the kinds of the resources in the package are `ChaosEngine` and `ChaosExperiment` only

#### Scenario: Permissions as text
- **WHEN** the README of the package is read
- **THEN** it lists the namespaced permissions Litmus publishes for pod deletion and says that TARGET creates none

### Requirement: Stable names, labels and annotations
The engine SHALL be named `<proposal id>-<first 12 characters of the digest>`, at most 48 characters. It SHALL carry the labels `target.internal/proposal-id`, `proposal-digest` with those 12 characters, `tool-version` and `litmus-version`, and annotations for the whole digest, the target ref, the observed entity refs and the snapshot id. Every label value MUST hold at most 63 characters.

#### Scenario: Name of the engine
- **WHEN** `complete` and `complete-retitled` are exported
- **THEN** the two engine names start with the same `id` and end with different 12-character suffixes, each the start of the digest of its proposal

#### Scenario: Refs travel as annotations
- **WHEN** `complete` is exported
- **THEN** `component:default/hub-selector`, the snapshot id of the origin and the 64-character digest are annotation values, and no label value holds a `:` or more than 63 characters

### Requirement: Package README
The README SHALL tell the person who runs the package: what applying does; the commands that start and stop the experiment; those that export the ChaosResult and the ChaosEngine; what the cluster must already have. It MUST state that applying replaces a `pod-delete` ChaosExperiment of that namespace and starts an engine waiting for one; that Litmus 3.33.0 has no opt-in of the workload; that the number of replicas is not known to TARGET; and that TARGET records no approval.

#### Scenario: Start, stop and export
- **WHEN** the README of the package of `complete` is read
- **THEN** it gives a command that sets the engine to `active`, one that sets it to `stop`, and two that export the ChaosResult and the ChaosEngine, each with the engine name and the namespace `shop`

#### Scenario: Warnings
- **WHEN** the README is read
- **THEN** it holds the sentence "Litmus 3.33.0 has no opt-in of the workload: any pod the selector matches, in a namespace where the service account may delete pods, can be deleted.", the two warnings about the ChaosExperiment, and the statement that with one replica "one pod" is every pod

#### Scenario: Nothing says the owner agreed
- **WHEN** every file of every golden package is searched
- **THEN** no text says or implies that the owner of the workload agreed, opted in or approved

### Requirement: Deterministic export and golden packages
The same proposal, tool version and export configuration SHALL give a byte-identical package. No file of a package holds a time or a random value. Each exportable fixture has a golden package, and the exported files MUST equal it byte for byte.

#### Scenario: Two exports
- **WHEN** `complete` is exported twice into two directories
- **THEN** the four files of one are byte-identical to those of the other

#### Scenario: Golden package
- **WHEN** `complete` and `complete-json` are exported
- **THEN** each equals the golden package of `complete`, file by file

### Requirement: Offline validation against the pinned CRDs
The verification suite SHALL validate the two manifests of every golden package against the CRD schemas published for Litmus 3.33.0, vendored and identified by their SHA-256, with unknown fields refused wherever a schema is closed. The documentation of the export MUST say what this cannot catch: those schemas accept any field directly under the specification of an engine.

#### Scenario: Golden manifests are valid
- **WHEN** the verification suite validates `chaosengine.yaml` and `chaosexperiment-pod-delete.yaml` of the golden package of `complete`
- **THEN** both are accepted

#### Scenario: Unquoted value is caught
- **WHEN** a copy of the golden engine with `TOTAL_CHAOS_DURATION` written as the number 30 is validated
- **THEN** it is refused

#### Scenario: Vendored CRDs changed
- **WHEN** the vendored CRD file no longer has the SHA-256 `0e91c8b555d92ae04464813dd65f7aac2df279731670116f9a67678616a5a8d4`
- **THEN** the verification suite fails

### Requirement: Export depends on the contract alone
The export SHALL be built from the proposal contract and from nothing else of TARGET: not the graph, the analysis, the dossier, the snapshot store or the service, and no Kubernetes or Litmus client library. The verification suite MUST fail when that dependency rule is broken, in any kind of dependency, and MUST fail when the rule can no longer be checked.

#### Scenario: Dependency tree of the export
- **WHEN** the dependency tree of the export component is listed with every feature and target
- **THEN** it holds the contract component and neither the graph and analysis component nor a Kubernetes client

#### Scenario: Rule broken
- **WHEN** the export component is given the graph and analysis component as a development dependency
- **THEN** the verification suite fails and names the dependency

### Requirement: Package runs under the pinned Litmus
On a cluster that has the CRDs and the operator of Litmus 3.33.0 and the service account, a package SHALL be accepted by a server-side dry run; applied, it SHALL create a stopped engine and no pod; once a person sets the engine to `active`, the experiment SHALL run and leave a ChaosResult that `execution-results` can attach. This is verified on the test cluster of the harness, outside the main verification suite, and TARGET itself runs none of these steps.

#### Scenario: Dry run
- **GIVEN** the test cluster with the pinned Litmus installed
- **WHEN** the harness submits the golden package of `complete` as a server-side dry run
- **THEN** the cluster accepts both manifests

#### Scenario: Applied, then started by the harness
- **GIVEN** the test cluster, a fixture workload of two replicas that the selector matches and that answers the probe URL, and a package exported for it
- **WHEN** the harness applies the package
- **THEN** the engine exists with no status and no experiment pod
- **AND** after the harness sets it to `active`, a ChaosResult with verdict `Pass` appears, and attaching it gives a result that reads `supports`
