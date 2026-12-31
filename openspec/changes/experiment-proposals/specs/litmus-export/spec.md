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
A package SHALL be exactly four files: `README.md` and `package.json` at its root, and `manifests/chaosengine.yaml` and `manifests/chaosexperiment-pod-delete.yaml`. `package.json` is a document of `apiVersion` `target.internal/v1alpha1` and `kind` `LitmusPackage` that holds the proposal id and digest, the tool version, the Litmus version and mode, the environment, and for each of the three other files its path and SHA-256. A package holds nothing a cluster must already have.

#### Scenario: Files of the package
- **WHEN** `complete` is exported
- **THEN** the directory holds the four files and no other, and `package.json` names the `id` and the digest that `target proposal validate` prints for `complete`, the tool version, Litmus `3.33.0` and the environment `kind-test`

#### Scenario: Hashes match the files
- **WHEN** the SHA-256 of each of the three other files is computed
- **THEN** each equals the hash `package.json` gives for it

### Requirement: Manifests in a directory of their own
The directory `manifests/` of a package SHALL hold the two Kubernetes manifests and nothing else, and no file at the root of a package SHALL be a Kubernetes manifest. The root of a package is not a directory to apply and not a GitOps source: `kubectl apply -f` on `manifests/` or on one of its files never meets `package.json`.

#### Scenario: Manifests apart from the package documents
- **WHEN** `complete` is exported and every file of the package is read as YAML or JSON
- **THEN** `manifests/` holds `chaosengine.yaml` and `chaosexperiment-pod-delete.yaml` and nothing else, the root holds `README.md`, `package.json` and no directory but `manifests/`, and `package.json`, of kind `LitmusPackage`, is in no directory that holds a manifest

### Requirement: Upstream fault file carried unmodified
`manifests/chaosexperiment-pod-delete.yaml` SHALL be the pod-delete fault file that Litmus 3.33.0 publishes, byte for byte, the same in every package. `package.json` SHALL give its source and its SHA-256, and the verification suite MUST fail when the bytes carried differ from the recorded hash. The upstream file names no namespace: the namespace it is applied to is given by the command of the README, never by the file.

#### Scenario: Same bytes in every package
- **WHEN** `complete` and `complete-retitled` are exported
- **THEN** the two `manifests/chaosexperiment-pod-delete.yaml` files are byte-identical, and their SHA-256 is `f9c236981d17c1ad90a15031e9021b0748fa2b8f97697074eaed4e725f0a54f0`

#### Scenario: No namespace in the fault file
- **WHEN** `manifests/chaosexperiment-pod-delete.yaml` of the golden package of `complete` is read
- **THEN** its `metadata` holds no `namespace`, and the README is the only place of the package that says where it goes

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

### Requirement: Namespace of the workload is a name Kubernetes takes
The export SHALL accept a namespace only when it is a DNS-1123 label: 1 to 63 lower-case letters, digits and `-`, with no `-` at an end. Any other MUST be refused with `unsupported-parameter`. The README writes the namespace in commands, and `kubectl` takes an empty one for the namespace of the current context.

#### Scenario: Namespace that is no name
- **WHEN** `complete` is exported with its namespace set to an empty text, to `Shop`, to `-shop` or to `shop; true`
- **THEN** each is refused with `unsupported-parameter`, the text names `workload.namespace`, and nothing is written

### Requirement: Service account is a name Kubernetes takes
The export SHALL accept a service account only when it is a DNS-1123 subdomain: 1 to 253 lower-case letters, digits, `-` and `.`, each part between two dots starting and ending with a letter or a digit. Any other, an empty one among them, MUST be refused with `unsupported-parameter`: no cluster can hold an account of that name, and an engine that names one never runs.

#### Scenario: Service account that is no name
- **WHEN** `complete` is exported with its service account set to an empty text, to `Runner`, to `runner-` or to a text of 254 letters
- **THEN** each is refused with `unsupported-parameter`, the text names `workload.serviceAccount`, and nothing is written

### Requirement: Inert engine
The ChaosEngine of a package SHALL always carry `engineState: stop`, so that applying the package starts no experiment and deletes no pod. No option, proposal field or route SHALL produce an engine in another state, and TARGET offers nothing that changes that state on a cluster.

#### Scenario: Stopped engine
- **WHEN** `complete` is exported
- **THEN** `manifests/chaosengine.yaml` holds `engineState: stop`

#### Scenario: No way to export an active engine
- **WHEN** the options of `target proposal export` and the fields of the contract are listed
- **THEN** none sets the state of the engine

### Requirement: Workload coordinates and single-requirement selector
The engine SHALL always write the three coordinates of the workload: the namespace, the selector and the kind. The selector MUST be exactly one requirement of the form `key=value`; a proposal whose selector holds several requirements or a set-based form is refused with `unsupported-parameter`. The engine and the fault file are namespaced resources of that one namespace, and no cluster-scoped resource is emitted.

#### Scenario: Coordinates of the complete fixture
- **WHEN** `complete` is exported
- **THEN** the engine names the namespace `shop`, the selector `app=hub-selector` and the kind `deployment`, and its own namespace is `shop`

#### Scenario: Selector with two requirements
- **WHEN** `selector-multi`, whose selector is `app=hub-multi,tier=web`, is exported
- **THEN** it is refused with `unsupported-parameter`, the text says Litmus would select the pods that match either requirement, and nothing is written

#### Scenario: Set-based selector
- **WHEN** `selector-set-based`, whose selector is `app in (hub-set, hub-set-canary)`, is exported
- **THEN** it is refused with `unsupported-parameter` and nothing is written

### Requirement: Only the deployment kind is exported
The export SHALL write the kind `deployment` and no other. A proposal whose workload kind is `statefulset` or `daemonset`, which the contract accepts, MUST be refused with `unsupported-parameter`, the text naming the kind and saying that the export takes `deployment` only. The limit is lifted by a change of this requirement.

#### Scenario: Kind the export does not take
- **WHEN** `kind-statefulset` and `kind-daemonset`, valid and complete proposals whose workload kind is `statefulset` and `daemonset`, are exported
- **THEN** each is refused with `unsupported-parameter`, the text names the kind and says the export takes `deployment` only, and nothing is written

### Requirement: Selector form the export accepts
The export SHALL accept a selector only when it is one `key=value` with a non-empty key, a non-empty value and a single `=`. `key!=value`, `key==value`, a key alone, `!key`, an empty key and an empty value MUST each be refused with `unsupported-parameter`, the text naming the form found. The selector is given to Litmus as written and is not narrowed to one workload: the engine concerns every pod of the kind that carries the label in the namespace.

#### Scenario: Inequality, double equals and empty value
- **WHEN** `selector-not-equal`, whose selector is `app!=hub-selector`, `selector-double-equal`, whose selector is `app==hub-selector`, and `selector-empty-value`, whose selector is `app=`, are exported
- **THEN** each is refused with `unsupported-parameter`, the text names the form found and says the export takes `key=value` only, and nothing is written

### Requirement: Selector is a label Kubernetes takes
The key and the value of the selector SHALL each follow the grammar of a Kubernetes label: at most 63 letters, digits, `-`, `_` and `.`, starting and ending with a letter or a digit, the key with an optional prefix that is a DNS-1123 subdomain of at most 253 characters and a `/`. Any other MUST be refused with `unsupported-parameter`. A draft and the export hold a selector to one grammar.

#### Scenario: Selector that is no label
- **WHEN** `complete` is exported with its selector set to `-app=a`, to `app=a-`, to `a/b/c=d`, to `Example.com/app=a` or to `app=` and 64 letters
- **THEN** each is refused with `unsupported-parameter`, the text names `workload.selector`, and nothing is written

### Requirement: Fault tunables written out as quoted strings
The engine SHALL write every tunable that decides what is deleted, how and for how long, each as a quoted string, leaving none to a default of the fault: `TOTAL_CHAOS_DURATION` and `CHAOS_INTERVAL` in seconds, `FORCE`, `PODS_AFFECTED_PERC`, and the fixed tunables below. It MUST NOT write `TARGET_PODS`, `NODE_LABEL`, `annotationCheck`, `labelMatchMode`, or any field on which the published CRD files of 3.33.0 differ.

#### Scenario: Tunables of the complete fixture
- **WHEN** `complete` is exported
- **THEN** the engine holds `TOTAL_CHAOS_DURATION` `"30"`, `CHAOS_INTERVAL` `"10"`, `FORCE` `"false"`, `PODS_AFFECTED_PERC` `"0"`, `SEQUENCE` `"parallel"`, `RAMP_TIME` `"0"`, `RANDOMNESS` `"false"`, `POD_TERMINATION_ORDER` `"random"` and `DEFAULT_HEALTH_CHECK` `"true"`
- **AND** it holds `jobCleanUpPolicy: retain` and a `statusCheckTimeouts` whose `delay` is 2 and whose `timeout` is the recovery observation of `complete`, in seconds

#### Scenario: Strings stay strings for another reader
- **WHEN** `manifests/chaosengine.yaml` is read by a YAML reader other than the one that wrote it
- **THEN** every value of the fault's environment, every response code and every probe timing is read as a string, not as a number or a boolean

#### Scenario: Fields never written
- **WHEN** the golden engine of every exportable fixture is searched
- **THEN** `TARGET_PODS`, `NODE_LABEL`, `annotationCheck`, `labelMatchMode`, `initialDelaySeconds`, `sloProbe` and `evaluationTimeout` do not occur

### Requirement: Fixed tunables and the recovery observation
The engine SHALL write `PODS_AFFECTED_PERC` `"0"` for one pod and the percent otherwise. It SHALL always write `FORCE` `"false"`, `SEQUENCE` `"parallel"`, `RAMP_TIME` `"0"`, `RANDOMNESS` `"false"`, `POD_TERMINATION_ORDER` `"random"`, `DEFAULT_HEALTH_CHECK` `"true"` and `jobCleanUpPolicy: retain`; no proposal field or option changes them. `statusCheckTimeouts` SHALL hold `delay` 2 and, as `timeout`, the recovery observation in seconds.

#### Scenario: Fixed tunables cannot be set
- **WHEN** the fields of the contract and the options of `target proposal export` are listed
- **THEN** none sets a forced termination, the sequence, the ramp time, the randomness, the termination order or the clean-up policy

#### Scenario: Never a forced deletion
- **WHEN** the golden engine of every exportable fixture is searched
- **THEN** `FORCE` is the quoted string `"false"` in each, and `"true"` is the value of no `FORCE`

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

### Requirement: Environment named in the package, cluster unknown
The engine SHALL carry the annotation `target.internal/environment` with the environment the package was exported for, and `package.json` SHALL name it. The check of the allow-lists is on a name and binds a package to no cluster: the manifests of two environments that share a namespace and a selector differ by that annotation alone, and nothing in the export or in a package verifies where it is applied.

#### Scenario: Environment named in the engine
- **WHEN** `complete`, whose environment is `kind-test`, is exported
- **THEN** the engine carries the annotation `target.internal/environment` with the value `kind-test`, and `package.json` names the same environment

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

### Requirement: README has the pods counted before the start
Before the command that starts the experiment, the README SHALL give the command that lists the pods the selector matches, and say not to start with fewer than two of them ready, because the run would test the restart of one pod. TARGET counts none: it queries no cluster.

#### Scenario: Count the pods before the start
- **WHEN** the README of the package of `complete` is read
- **THEN** before the command that sets the engine to `active` it gives `kubectl get pods -n shop -l app=hub-selector`, and says that with fewer than two ready the experiment is not to be started, because the run would test the restart of one pod

### Requirement: README keeps the log of the run
An aborted run deletes the pod of the experiment and its log, which alone shows whether a failed probe came before or after the first deletion. The README SHALL give, after the command that starts, the one that lists that pod by the labels of this package and the one that follows its log into a file until the experiment ends, and say to run them while the run goes on. It MUST say what is lost otherwise.

#### Scenario: Log followed to a file
- **WHEN** the README of the package of `complete` is read
- **THEN** between the command that starts and those that export, one command writes the whole log of the pods labelled with the id and the short digest of `complete` to `experiment.log`, with no name left for a person to fill in

### Requirement: README says when a run has ended
The README SHALL give one command that prints the status of the engine and the verdict, and say which values mean that the run has ended. It MUST say what an empty status means a minute after the start, what a status with no experiment pod means, and what a refused apply means.

#### Scenario: Ended, or never started
- **WHEN** the README of the package of `complete` is read
- **THEN** it says the run has ended at `completed` or `stopped` followed by a verdict other than `Awaited`, that an empty line means that no operator acts on the namespace, and that `no matches for kind` means that the CRDs are missing

### Requirement: README sends the run back and cleans up
After the export, the README SHALL say which files go back to whoever handed the package over and the command that attaches them. It SHALL then say what a run leaves in the namespace, and give the commands that delete the engine and the ChaosResult of this package by name. It MUST say that nothing is deleted before the export, and that the ChaosExperiment `pod-delete` may serve other engines of the namespace before it gives the command that deletes it.

#### Scenario: Clean up after the export
- **WHEN** the README of the package of `complete` is read
- **THEN** every command that deletes comes after the two that export, the engine and the ChaosResult are deleted by name, and the list of the engines of the namespace comes before the deletion of the ChaosExperiment

#### Scenario: Nothing left on the test cluster
- **GIVEN** the test cluster of the harness, after a run whose files were exported
- **WHEN** the harness runs the commands of the clean-up as the README writes them
- **THEN** no engine, result, experiment, job or pod of the package is left, and the pods of the workload are

### Requirement: README points to the preparation of the namespace
The README SHALL give the address of the guide that prepares a namespace, beside what the cluster must already have. The package MUST carry no part of that preparation.

#### Scenario: Address of the guide
- **WHEN** the README of the package of `complete` is read
- **THEN** it gives the address of the guide, and the package holds no Role, no RoleBinding and no ServiceAccount

### Requirement: README names the environment and the reach of the selector
The README SHALL open with the environment the package was exported for and the sentence "TARGET cannot tell which cluster this is applied to.". It MUST state that the selector may match the pods of several workloads, that Litmus picks among all of them, and that the reading of a result assumes the deleted pod serves the probe URL.

#### Scenario: Environment and cluster at the top
- **WHEN** the README of the package of `complete` is read
- **THEN** its first lines name the environment `kind-test` and hold the sentence "TARGET cannot tell which cluster this is applied to."

#### Scenario: Selector that spans workloads
- **WHEN** the README of the package of `complete` is read
- **THEN** it says that every pod of kind `deployment` carrying `app=hub-selector` in `shop` can be picked, that this can be the pods of more than one workload, and that the reading of a result assumes the deleted pod serves the probe URL

### Requirement: README states that a disruption budget does not protect
The README SHALL state that a PodDisruptionBudget does not hold back the deletions of the fault: Litmus deletes through the pod API, which does not consult a budget. No text of a package MAY say or imply that a budget limits what a run deletes.

#### Scenario: Budget named in the README
- **WHEN** the README of the package of `complete` is read
- **THEN** it says that a PodDisruptionBudget on the workload does not hold back a deletion by the fault

### Requirement: README apply commands
The README SHALL give one apply command per manifest, each naming its file under `manifests/` and the namespace with `-n`, the fault file first, and no command that applies a directory. It MUST state that the fault file names no namespace, so that applied without `-n` it goes to the namespace of the current context and replaces a `pod-delete` ChaosExperiment there, and that the root of the package is not a GitOps source.

#### Scenario: Apply commands name the file and the namespace
- **WHEN** the README of the package of `complete` is read
- **THEN** it gives `kubectl apply -n shop -f manifests/chaosexperiment-pod-delete.yaml` and `kubectl apply -n shop -f manifests/chaosengine.yaml`, in that order, and no command that applies a directory
- **AND** it says that the fault file names no namespace and what applying it without `-n` does, and that the root of the package is not a GitOps source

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
- **WHEN** the verification suite validates `manifests/chaosengine.yaml` and `manifests/chaosexperiment-pod-delete.yaml` of the golden package of `complete`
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

### Requirement: Harness acts on its own kind cluster only
Every harness task that installs Litmus, submits a dry run, applies a package or starts an experiment SHALL name, in every command it sends, the Kubernetes context of the kind cluster the harness created, and MUST refuse to run when that cluster does not exist. No script of the repository applies or starts anything on the current context.

#### Scenario: Another context is current
- **GIVEN** a machine whose current Kubernetes context is not the kind cluster of the harness, and where that cluster does not exist
- **WHEN** a harness task that installs Litmus, submits a dry run or starts an experiment is run
- **THEN** it fails before sending any request, names the context it would have needed, and the current context received nothing
