---
title: Command line
description: The commands of target, the options of each, the environment variables and the exit status.
audience: users, contributors
status: active
updated: 2026-12-31
---

# Command line

One binary, `target`. `target --help` and `target <command> --help` print what this page
holds, for the installed version; `target --version` prints the version.

## Commands

| Command | Does |
|---|---|
| `target ingest` | reads a catalog (`--catalog-url`) or files (`--from-file`) and stores one snapshot; an unchanged catalog gives the same snapshot id |
| `target coverage` | how completely the snapshot declares its entities and their dependencies: the first thing to read on a new catalog |
| `target targets` | every Component, API and Resource with its blast radius (an upper bound over declared dependencies), exposure, fan-in, fan-out, depth and betweenness, its labels and their evidence |
| `target dossier <entity-ref>` | the dossier of one target |
| `target whatif --remove <entity-ref>` | what the declared graph loses without some nodes or edges; the snapshot is never changed |
| `target diff <snapshot-a> <snapshot-b>` | the records added, removed and changed between two snapshots |
| `target proposal draft <entity-ref>` | the draft of an [experiment proposal](experiment-proposals.md#drafts) for one labelled target, or why there is none |
| `target proposal validate <file>` | whether an [experiment proposal](experiment-proposals.md) is valid, and whether it is complete |
| `target proposal export <file>` | the [package](experiment-proposals.md#the-package) of a complete proposal: files for Litmus that somebody else applies and starts |
| `target proposal status [<dir>]` | of each stored proposal, whether it is complete, whether its origin still holds, and its results |
| `target result attach <proposal-file>` | writes the [result](experiment-proposals.md#results) of a run somebody else executed beside its proposal, from the exported ChaosResult |
| `target serve` | the read-only HTTP API |
| `target completions <bash\|zsh\|fish>` | the completion script of every command, option and listed value, for one shell |

`coverage`, `targets`, `dossier`, `whatif`, `proposal draft` and `proposal status` take
`--snapshot <id|latest|path>`; the first four and `diff` take `--format table|json|md`; every
command takes `--help`, and every command but `completions`, `proposal validate`,
`proposal export` and `result attach` takes `--data-dir`. The JSON a command prints is the document the
[HTTP API](http-api.md) serves: [Output documents](output-documents.md).

## Exit status

| Status | Means |
|---|---|
| `0` | the command did what it was asked |
| `1` | it failed: one line on standard error says why, and no snapshot was stored |
| `2` | the command line could not be read |

The cases at the edge: [Exit status](exit-status.md).

## Environment variables

With every flag and its default in one table: [Configuration](configuration.md).

| Variable | Read by | Holds |
|---|---|---|
| `TARGET_DATA_DIR` | every command but `completions`, `proposal validate`, `proposal export` and `result attach` | the default of `--data-dir`; without it, `data` |
| `TARGET_CATALOG_URL` | `ingest`, `serve` | the default of `--catalog-url` |
| `TARGET_CATALOG_TOKEN` | `ingest`, `serve` | the token the catalog is read with. It has no flag and is read from nowhere else; it needs the `catalog.entity.read` permission only |
| `TARGET_API_TOKEN` | `serve` | the bearer token every path under `/api/` asks for. It has no flag |
| `TARGET_APP_BASE_URL` | `dossier`, `serve` | the default of `--app-base-url` |
| `TARGET_ALLOWED_ENVIRONMENTS` | `proposal export`, `serve` | the default of `--allow-environment`: names separated by commas, with no space taken off |
| `TARGET_PROPOSALS_DIR` | `proposal status`, `serve` | the proposals directory, when none is given |

## Options shared by several commands

| Option | Default | Commands | Sets |
|---|---|---|---|
| `--data-dir <DIR>` | `TARGET_DATA_DIR`, else `data` | all but `completions`, `proposal validate`, `proposal export` and `result attach` | the directory that holds the snapshots; created by `ingest` when missing |
| `--snapshot <ID\|latest\|PATH>` | `latest` | `coverage`, `targets`, `dossier`, `whatif`, `proposal draft`, `proposal status` | the snapshot to read: a full id, `latest`, or the path of a snapshot file |
| `--format <table\|json\|md>` | `table` | `coverage`, `targets`, `dossier`, `whatif`, `diff` | aligned text for a terminal, JSON, or Markdown |
| `--list-limit <N>` | 25 for `coverage`, 20 for `dossier`, 50 for `targets`, `whatif` and `diff` | the same five | how many items of each list the table and Markdown formats show; `0` shows them all. Counts are never cut |
| `--threads <N>` | the parallelism available to the process | `targets`, `dossier`, `whatif`, `proposal draft`, `proposal status`, `serve` | the worker threads of the analysis; the output is the same, byte for byte, whatever the number |

### Analysis configuration

`coverage`, `targets`, `dossier`, `whatif`, `proposal draft`, `proposal status` and `serve` take the
same configuration. It changes what is computed from a snapshot and never the snapshot.

| Option | Default | Sets |
|---|---|---|
| `--exclude-type <TYPE>` | `library` | a component type to exclude, matched exactly; repeat the flag or separate the types with commas. Giving the flag replaces the default list, and an empty value excludes nothing |
| `--top-percent <PERCENT>` | 5 | `p`: a rank-based label needs a rank in the top `p` percent of its population; rank 1 is always inside |
| `--fan-in-floor <N>` | 5 | the least direct fan-in of the label `fan-in-hub` |
| `--fan-out-floor <N>` | 5 | the least direct fan-out of the label `fan-out-hub` |
| `--transit-floor <N>` | 5 | the least betweenness, before normalization, of the label `transit-point` |
| `--potential-spof-floor <N>` | 5 | the least blast radius, an upper bound over declared dependencies, of a Potential SPOF |
| `--separated-floor <N>` | 5 | `s`: the least number of nodes the label `cluster-coupling` needs separated from the largest piece of an island |
| `--platform-entity <REF>` | none | an entity to mark as a platform entity, as a full entity ref; repeat the flag or separate the refs with commas. The mark is a badge: it changes no value, no rank, no label and no order |

## `target ingest`

Standard output starts with the line `snapshot <id>`. From files, no network and no token are
used.

| Option | Default | Sets |
|---|---|---|
| `--catalog-url <URL>` | `TARGET_CATALOG_URL` | the URL of the Backstage backend to read |
| `--from-file <PATH>` | | files instead of a catalog: an entity YAML file (one entity per document, as the catalog API returns it), a directory of `.yaml` and `.yml` files such as a fixture directory, or a canonical graph file (JSON with `nodes` and `edges`) |
| `--retention <N>` | 30 | how many snapshots to keep, by last-seen time; the latest and the one a running service serves are always kept |
| `-v`, `--verbose` | | prints the numbers of the catalog fetch on standard error |
| `--debug` | | prints each step and each request to the catalog on standard error as it happens: the URL, the status, the size of a page, every wait. Never an entity, a response body or the token |

## `target coverage`

The report holds no assessment: whether the catalog supports the analysis is for the operator
to say. It takes the shared options and the analysis configuration, and no other.

## `target targets`

A filter selects rows and changes no value: every value, rank and population is computed on
the whole snapshot. There is no combined score.

| Option | Default | Sets |
|---|---|---|
| `--sort <DIMENSION>` | `blast-radius` | the dimension to sort by, the greatest value first; ties are in the order of the entity refs. One of `blast-radius`, `exposure`, `fan-in`, `fan-out`, `depth-above`, `depth-below`, `betweenness`, `dependent-systems`, `dependent-owners` |
| `--ascending` | | the smallest value first |
| `--kind <KIND>` | | keeps the targets of this kind: `component`, `api` or `resource`; repeatable |
| `--system <REF>` | | keeps the targets that declare this system, as a full entity ref; repeatable |
| `--domain <REF>` | | keeps the targets whose system declares this domain; repeatable |
| `--owner <REF>` | | keeps the targets that declare this owner; repeatable |
| `--label <LABEL>` | | keeps the targets, and the dependency edges, that carry this label: `potential-spof`, `transit-point`, `fan-in-hub`, `fan-out-hub`, `cycle-member`, `cluster-coupling`, `shared-resource` or `shared-api`; repeatable |
| `--platform <all\|only\|hide>` | `all` | which targets the platform marking selects; with `hide` the output says how many were filtered out |

## `target dossier`

`target dossier <ENTITY_REF>`: the ref of a Component, an API or a Resource, such as
`resource:default/db`, read in any case; the namespace `default` may be left out. A ref the
snapshot does not hold fails as not found; a Group, a System or a component of an excluded
type fails as invalid.

The dossier has ten sections, always in this order: target, snapshot, analysis configuration,
why, impact, exposure, surfaces to probe, investigation questions, unknowns and confidence.

| Option | Default | Sets |
|---|---|---|
| `--app-base-url <URL>` | `TARGET_APP_BASE_URL`, else no link | the base URL of the Backstage app: the dossier then links to the entity page of the target |
| `--edge-limit <N>` | 10 | the most dependency edges the surfaces list, by edge betweenness and then edge id |
| `--neighbor-share <SHARE>` | 0.5 | the least share of the direct neighbours of the target that must declare a dependency edge themselves for that confidence check to pass, between 0 and 1 |

## `target whatif`

The removal is made on a copy in memory. At least one of `--remove` and `--remove-edge`; at
most 50 removals together. A ref or an edge the snapshot does not hold fails as not found;
one outside the dependency projection (a Group, a containment edge) fails as invalid.

| Option | Sets |
|---|---|
| `--remove <REF>...` | a node to remove, as a full entity ref such as `resource:default/db`; give several refs or repeat the flag |
| `--remove-edge <SOURCE,CLASS,TARGET>` | one dependency edge to remove, with two full entity refs and a class: `technical`, `infrastructure`, `api-consumption` or `api-provision`. The edges of other classes between the same two nodes stay; repeatable |
| `--recompute-betweenness` | recomputes node and edge betweenness on the reduced graph, and lists every value that changes. Without it the result holds no betweenness value and says so |

## `target diff`

`target diff <SNAPSHOT_A> <SNAPSHOT_B>`: each a full id, `latest`, or the path of a snapshot
file. A record present only in A is removed, one present only in B is added, and one present
in both with a different record is changed, with the names of the fields that differ. The
diff computes no analysis of either snapshot.

## `target proposal draft`

`target proposal draft <ENTITY_REF>`: one ref, read as `target dossier` reads it. There is no form
for several targets. The command prints one answer, a draft or a refusal, and stores nothing:
redirect it to a file to keep it. What a draft holds, and which labels give one:
[Drafts](experiment-proposals.md#drafts).

| Option | Default | Sets |
|---|---|---|
| `--label <LABEL>` | the first the target carries of `potential-spof`, `fan-in-hub` and `transit-point`; `shared-api` for an API | the label the draft is for |
| `--format <yaml\|json>` | `yaml` | YAML is the proposal alone, or the refusal; JSON adds the digest, the snapshot and the configuration |

It takes `--snapshot`, `--data-dir`, `--threads` and the analysis configuration too: a floor that
was lowered for `target targets` must be given again here.

```bash
target ingest --from-file fixtures/backstage/workload-hints/entities.yaml
target proposal draft component:default/hub-selector > draft.yaml
target proposal validate draft.yaml
```

A refusal has a stable reason id. It is an answer: the status is `0`.

```bash
target proposal draft api:default/hub-api
```

```text
outcome: refusal
reason: no-label
explanation: "`api:default/hub-api` carries no label under the analysis configuration in force."
targetRef: api:default/hub-api
ids: []
```

The id of a dependency edge, `<source> <class> <target>` as one argument in quotes, is refused too,
as `edge-target`. A ref or an edge the snapshot does not hold fails as not found, with the status
`1`. The JSON: [Output documents](output-documents.md#proposal-draft).

## `target proposal validate`

`target proposal validate <FILE>`: read as JSON when the extension is `.json`, as YAML otherwise.
The document and its rules: [Experiment proposals](experiment-proposals.md). The command reads
that file and nothing else, no snapshot, no data directory and no clock, and writes nothing.

| Option | Default | Sets |
|---|---|---|
| `--format <text\|json>` | `text` | text for a terminal, or JSON |

```bash
target proposal validate fixtures/proposals/draft-as-generated.yaml
```

```text
valid, incomplete
id:     tgt-hub-selector-97126965a5
digest: 5d7faae8940afa291e92c9dbbe1a4a44f277e34d4b3990dace78841e6521b55b

To complete it, 4 reasons:
  - `workload.environment` is `missing`: a person must supply it
  - `workload.kind` is `missing`: a person must supply it
  - `workload.serviceAccount` is `missing`: a person must supply it
  - `validation.probes[0].url` is `missing`: a person must supply it

TARGET records no approval: `safety.approvalRequired` is a declaration for whoever runs the experiment.
```

The status is `0` for a valid proposal, complete or not, and `1` for a file that is unreadable or
invalid: its reasons, at most 100, are then on standard output, and their number on standard error. The JSON:
[Output documents](output-documents.md#proposal-validation).

## `target proposal export`

`target proposal export <FILE> --to litmus --output <DIR>`: read as JSON when the extension is
`.json`, as YAML otherwise. It writes the [package](experiment-proposals.md#the-package) of a
complete proposal. It reads that file and nothing else, no snapshot, no data directory, no cluster
and no clock, and it applies and starts nothing. The same file and version of the tool give the same
bytes. The steps: [Export a proposal and hand over the package](../how-to/export-a-proposal.md).

| Option | Default | Sets |
|---|---|---|
| `--to <PLATFORM>` | required | the platform: `litmus`, which is Litmus 3.33.0 in operator mode |
| `-o`, `--output <DIR>` | required | the directory of the package. It must not exist, or be empty, and it is not the working directory; the directory that holds it must exist |
| `--allow-environment <NAME>` | `TARGET_ALLOWED_ENVIRONMENTS`, else none | an environment you allow, compared with `workload.environment` as text, exactly; repeatable. Giving the flag replaces the variable. The list is empty by default, and an empty list allows none |

```bash
target proposal export fixtures/proposals/complete.yaml --to litmus --allow-environment kind-test --output package
```

```text
package: package
engine:  tgt-hub-selector-97126965a5-8d8cabb09eef, stopped

TARGET applied and started nothing. The README.md of the package says what applying does, and how to start and stop.
```

A refusal has the status `1`. Its message starts with a reason id, the first that holds in this
order, and no file and no directory is written:

| Reason id | The proposal |
|---|---|
| `unsupported-fault` | asks for another fault than `pod-delete` |
| `invalid` | is not a [valid](experiment-proposals.md#invalid) document |
| `incomplete` | is valid, and something is left for a person: each field is named |
| `unsupported-parameter` | holds a value the contract accepts and the export does not: a workload kind other than `deployment`, a selector that is not one `key=value` or whose key or value is no Kubernetes label, a namespace that is not a DNS-1123 label, or a service account that is not a DNS-1123 subdomain |
| `environment-not-allowed` | is for an environment that whoever exports does not allow |
| `litmus-version-mismatch` | asks for another Litmus than 3.33.0 |

The status is `1` too, without a reason id, when the file cannot be read or the directory cannot be
used. A package is written whole or not at all: an export that the system interrupts can leave a
hidden directory `.<name>.partial-<number>-<number>` beside the one asked, which is no package and
can be deleted.

## `target proposal status`

`target proposal status [<DIR>]`: of each proposal of a
[proposals directory](experiment-proposals.md#the-proposals-directory),
[three facts](experiment-proposals.md#the-three-facts) that are never folded into one: its
completeness, its origin and its results. Below them, the results whose proposal is not listed, the
ids several files have, and the files that could not be read, with their reasons. The directory is
read and never written, and nothing is stored.

| Option | Default | Sets |
|---|---|---|
| `<DIR>` | `TARGET_PROPOSALS_DIR` | the directory. With neither, the command line cannot be read, status `2` |
| `--format <table\|json>` | `table` | text for a terminal, with the text of the files escaped, or JSON |

It takes `--snapshot`, `--data-dir`, `--threads` and the analysis configuration too: a proposal
drafted under a lowered floor reads `changed` unless the same floor is given here.

```bash
target ingest --from-file fixtures/backstage/workload-hints/entities.yaml
target proposal status fixtures/directories/stored
```

The part of the output that lists the proposals:

```text
File               Target                          Label           Completeness  Origin   Results
-----------------  ------------------------------  --------------  ------------  -------  ---------------------------------------
one-inferred.yaml  component:default/hub-name      Potential SPOF  incomplete    current  none
complete.yaml      component:default/hub-selector  Potential SPOF  complete      current  supports, contradicts (another version)
```

The status is `0` when the directory was read, unreadable files included, and `1` when the directory
does not exist or cannot be read. In a data directory where nothing was ingested every origin is
`unknown` and the status is `0`; any other snapshot that cannot be read is a failure, `1`. The JSON:
[Output documents](output-documents.md#proposal-status).

## `target result attach`

`target result attach <PROPOSAL_FILE> --from <CHAOSRESULT_FILE>`: writes one
[result file](experiment-proposals.md#results) in the directory of the proposal, and changes no other
file. It reads the files named and nothing else, no snapshot, no data directory, no cluster and no
clock. The steps: [Attach the result of a run](../how-to/attach-a-result.md).

| Option | Default | Sets |
|---|---|---|
| `--from <CHAOSRESULT_FILE>` | required | the ChaosResult, as `kubectl get chaosresult <engine>-pod-delete -o yaml` gives it |
| `--engine <CHAOSENGINE_FILE>` | none: the time of the run is `not known` | the ChaosEngine of the same run, exported after it: the only file that holds the time of the run |

Each file is read as JSON when its extension is `.json`, as YAML otherwise, and has at most 262,144
bytes. The same files, under the same names, give the same result, name and bytes: attaching a run a
second time changes nothing, says `already attached`, and has the status `0`.

A refusal has the status `1`, and nothing is written. The run is refused when:

- the ChaosResult names another engine than the one that follows from the id and the digest of the
  proposal file, or another experiment than `pod-delete`: the message says whether it belongs to another
  proposal or to another version of this one, and names both engines;
- its verdict is `Awaited`: the run is not finished;
- a file is not what its option says, is too large or cannot be read, or the proposal is not valid;
- the ChaosEngine is of another engine, or was created again since the run;
- another file has the name of the result: it is kept.

## `target serve`

What it answers: [HTTP API](http-api.md). It writes nothing but its log, one JSON object per
record on standard error, and stops on SIGTERM or SIGINT once the requests in flight are
answered. It takes the analysis configuration, `--data-dir`, `--threads` and:

| Option | Default | Sets |
|---|---|---|
| `--listen <ADDRESS:PORT>` | `127.0.0.1:8080` | the address and port to listen on. Anything but a loopback address needs `TARGET_API_TOKEN` |
| `--log-level <LEVEL>` | `info` | `error`, `warn`, `info` (every request but the probes, every refresh, start and stop), `debug` (the probes too) or `trace` |
| `--app-base-url <URL>` | `TARGET_APP_BASE_URL`, else no link | the base URL of the Backstage app: every dossier then links to the entity page of its target |
| `--whatif-concurrency <N>` | 2 | the most what-if computations at once; one more is answered `503` with `Retry-After` |
| `--proposals-dir <DIR>` | `TARGET_PROPOSALS_DIR`, else none | the [proposals directory](experiment-proposals.md#the-proposals-directory), read again at each request that needs it and never written. Without one the service has no [stored proposal](http-api.md#stored-proposals) |
| `--allow-environment <NAME>` | `TARGET_ALLOWED_ENVIRONMENTS`, else none | an environment you allow a package for, as in [`proposal export`](#target-proposal-export); repeatable. No request can add one |
| `--catalog-url <URL>` | `TARGET_CATALOG_URL`, else no refresh | the URL of the Backstage backend to read again on an interval |
| `--refresh-interval <SECONDS>` | 300 | the seconds between two refreshes. The first one starts with the service; a refresh that takes longer than the interval delays the next one |
| `--collapse-threshold <PERCENT>` | 50 | a refresh that reads fewer than this share of the entities of the snapshot being served is refused, and the previous snapshot stays. `0` turns the guard off; zero entities is refused whatever this says |
| `--retention <N>` | 30 | how many snapshots to keep after each refresh, by last-seen time; the latest and the one the service serves are always kept |

## `target completions`

`target completions <bash|zsh|fish>` prints the script on standard output and reads nothing:
no snapshot, no data directory, no token. Where to write it:
[Install shell completion](../how-to/install-shell-completion.md).
