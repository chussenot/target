## MODIFIED Requirements

### Requirement: Read-only GET endpoint set

The service SHALL expose exactly these routes, all by GET: `/healthz`, `/readyz`, and under
`/api/v1`: `snapshots`, `snapshots/diff`, `coverage`, `targets`, `dossier`, `graph/neighborhood`,
`graph/path`, `graph/overview`, `whatif`, `proposals`, `proposal`, `proposal/package`, `results`,
`openapi.json`. Entity refs, edge ids, snapshot ids and proposal ids SHALL travel as query
parameters, never as path segments. A request with any other method MUST be refused with `405`
and MUST change no state.

#### Scenario: Entity ref passed as a query parameter

- **GIVEN** the service serves a snapshot of `linear-chain`
- **WHEN** a client sends `GET /api/v1/dossier?ref=<ref of a node of the chain>` with the ref percent-encoded in the query string
- **THEN** the response status is `200` and the `target` section of the dossier describes that node

#### Scenario: Write method refused

- **GIVEN** the service serves a snapshot of `star`
- **WHEN** a client sends `POST`, `PUT`, `PATCH` or `DELETE` to `/api/v1/whatif`
- **THEN** the response status is `405` for each of the four methods
- **AND** the list returned by `GET /api/v1/snapshots` is the same before and after

#### Scenario: Write method refused on the proposal routes

- **GIVEN** the service serves a snapshot of `workload-hints` with the proposals directory `stored`
- **WHEN** a client sends `POST`, `PUT`, `PATCH` or `DELETE` to `/api/v1/proposals`, `/api/v1/proposal`, `/api/v1/proposal/package` and `/api/v1/results`
- **THEN** every response status is `405`, and every file of `stored` has the bytes it had before

### Requirement: Response envelope

A successful JSON response under `/api/v1` SHALL carry `snapshot` with `id`, `firstIngestedAt`,
`lastSeenAt` and `toolVersion`, `analysis` with `excludedTypes`, `excludedCounts` and
`thresholds`, and its payload, an object or a list, under `data`; the envelope is the same on
every such endpoint for one snapshot. The exceptions are those the requirement "Envelope
exceptions" lists, and no other.

#### Scenario: Envelope states what was excluded

- **GIVEN** the service serves a snapshot of `library-pass-through` with the default configuration
- **WHEN** a client requests `GET /api/v1/targets`
- **THEN** `analysis.excludedTypes` contains `library` and `analysis.excludedCounts` reports at least one excluded component
- **AND** `snapshot.id`, `snapshot.firstIngestedAt`, `snapshot.lastSeenAt` and `snapshot.toolVersion` are present

#### Scenario: Same envelope across endpoints

- **GIVEN** the service serves one snapshot of `diamond` and no refresh happens
- **WHEN** a client requests `coverage`, `targets` and `graph/overview`
- **THEN** the three responses carry identical `snapshot` and `analysis` objects

#### Scenario: Proposal routes that depend on the snapshot

- **GIVEN** the service serves a snapshot of `workload-hints` with the proposals directory `stored`
- **WHEN** a client requests `proposals`, `proposal?id=<id of complete>` and `proposal?ref=component:default/hub-selector`
- **THEN** each response carries the `snapshot` and `analysis` objects that `targets` carries, and its payload under `data`

## ADDED Requirements

### Requirement: Envelope exceptions

Exceptions to the response envelope: `openapi.json`; the dossier, whose sections
stand beside `snapshot` and `analysis` without `data`; the diff, which compares two snapshots
and names them `from` and `to`; and the package and the results, which depend on no snapshot
and SHALL carry `toolVersion` alone, without `snapshot` and `analysis`.

#### Scenario: Package and results carry no snapshot

- **GIVEN** the service serves a snapshot of `workload-hints` with the proposals directory `stored` and `kind-test` allowed
- **WHEN** a client requests `proposal/package?id=<id of complete>` and `results?proposal=<id of complete>`
- **THEN** neither response holds `snapshot` or `analysis`, both hold `toolVersion`, and both are byte-identical before and after a refresh to another snapshot

### Requirement: Stored proposals list endpoint

`GET /api/v1/proposals` SHALL return the stored proposals of the proposals directory, each with
its file name, id, digest, title, target ref, label id and the three computed facts owned by
`execution-results`, and apart from them the files that could not be read, with their reasons.
`ref=<entity ref>` SHALL keep the proposals whose origin names that target; a ref the snapshot
does not hold MUST return `404`. The list is sorted by id.

#### Scenario: Stored directory

- **GIVEN** the service serves a snapshot of `workload-hints` with the proposals directory `stored`
- **WHEN** a client requests `GET /api/v1/proposals`
- **THEN** `data` lists `complete` and `one-inferred` with completeness, origin and results each, and lists `broken.yaml` apart with its reason

#### Scenario: Filter by target

- **GIVEN** the same service
- **WHEN** a client requests `GET /api/v1/proposals?ref=component:default/hub-selector`
- **THEN** the list holds the proposals whose target is `hub-selector` and no other

#### Scenario: Unknown ref in the filter

- **WHEN** a client requests `GET /api/v1/proposals?ref=component:default/nope`
- **THEN** the response status is `404` with a problem document

#### Scenario: Stored proposal whose target left the snapshot

- **GIVEN** the service serves a snapshot of `workload-hints-changed`, which no longer holds `hub-both`, and a proposals directory that holds a proposal whose target is `hub-both`
- **WHEN** a client requests `GET /api/v1/proposals` without `ref`
- **THEN** that proposal is listed, with the origin `gone`

### Requirement: Stored proposal endpoint

`GET /api/v1/proposal?id=<id>` SHALL return one stored proposal, the document as stored, with
its digest and its three computed facts. An id that no readable stored file carries MUST return
`404`. A request that gives both `id` and `ref` or `edge`, or none of the three, MUST return
`400`.

#### Scenario: Stored proposal by id

- **GIVEN** the service serves a snapshot of `workload-hints` with the proposals directory `stored`
- **WHEN** a client requests `GET /api/v1/proposal?id=<id of complete>`
- **THEN** `data` holds the proposal, whose canonical JSON has the digest `target proposal validate` prints for `complete`, and its completeness, origin and results

#### Scenario: Unknown id

- **WHEN** a client requests `GET /api/v1/proposal?id=tgt-nope-0000000000`
- **THEN** the response status is `404` with a problem document

#### Scenario: Ambiguous request

- **WHEN** a client requests `GET /api/v1/proposal` with no parameter, or with both `id` and `ref`
- **THEN** the response status is `400` with a problem document naming the parameters

### Requirement: Draft endpoint

`GET /api/v1/proposal?ref=<entity ref>` with an optional `label=<id>`, or `?edge=<edge id>`,
SHALL return the draft or the refusal that `proposal-generation` gives for that one target on
the served or pinned snapshot, with the label chosen and the other labels that give a draft. It
SHALL be computed from the whole dossier, whatever limit the dossier route applies, and stores
nothing. An unknown ref or edge id MUST return `404`, an unknown label id `400`.

#### Scenario: Draft of a hub

- **GIVEN** the service serves a snapshot of `workload-hints`
- **WHEN** a client requests `GET /api/v1/proposal?ref=component:default/hub-selector&label=potential-spof`
- **THEN** the response status is `200`, and `data` holds the outcome `draft`, the proposal and its digest

#### Scenario: Unknown ref and unknown label

- **WHEN** a client requests a draft for `component:default/nope`, and for `hub-selector` with `label=not-a-label`
- **THEN** the first response status is `404` and the second `400`, each with a problem document

#### Scenario: Drafts without a proposals directory

- **GIVEN** the service started without a proposals directory
- **WHEN** a client requests the draft of `hub-selector`
- **THEN** the response status is `200` and the draft is the one the command prints

### Requirement: Refusal answered with 200 and a typed body

A draft or a package that is refused SHALL be answered with `200` and a body whose outcome is
`refusal`, with the stable reason id, the reason in words and what it concerns. A problem
document is kept for a request that cannot be understood, an id or ref that does not exist, and
a service that is not ready.

#### Scenario: Refused draft

- **GIVEN** the service serves a snapshot of `proposal-rows`
- **WHEN** a client requests `GET /api/v1/proposal?ref=api:default/pay-api`
- **THEN** the response status is `200`, the media type is `application/json`, the outcome is `refusal` and the reason id is `multi-provider-api`

#### Scenario: Refused draft of an edge

- **GIVEN** the service serves a snapshot of `bridge`
- **WHEN** a client requests `GET /api/v1/proposal?edge=<id of l1 → r1>`
- **THEN** the response status is `200` and the reason id is `edge-target`

#### Scenario: Refused package

- **GIVEN** the service serves with the proposals directory `stored` and `kind-test` allowed
- **WHEN** a client requests `GET /api/v1/proposal/package?id=<id of one-inferred>`
- **THEN** the response status is `200`, the outcome is `refusal`, the reason id is `incomplete`, and the body holds no file

### Requirement: Proposal as YAML over HTTP

`GET /api/v1/proposal` SHALL accept `format=json` (default) and `format=yaml`. With
`format=yaml` the body SHALL be the proposal alone, as YAML with media type `application/yaml`,
the snapshot id travelling in `X-Target-Snapshot`. A refusal is JSON whatever the format asked:
the body and the media type of `format=json`. Any other value MUST return `400`. Errors stay
problem documents whatever the format asked.

#### Scenario: YAML draft

- **GIVEN** the service serves a snapshot of `workload-hints`
- **WHEN** a client requests the draft of `hub-selector` under `potential-spof` with `format=yaml`
- **THEN** the body is byte-identical to the output of `target proposal draft component:default/hub-selector --label potential-spof` on the same snapshot, and `X-Target-Snapshot` holds the snapshot id, which is also the snapshot id the origin of the body names

#### Scenario: YAML of a stored proposal

- **WHEN** a client requests `proposal?id=<id of complete>&format=yaml`
- **THEN** the body is a YAML document that `target proposal validate` reports valid, with the digest of `complete`

#### Scenario: Refusal asked as YAML

- **GIVEN** the service serves a snapshot of `proposal-rows`
- **WHEN** a client requests `GET /api/v1/proposal?ref=api:default/pay-api&format=yaml`
- **THEN** the response status is `200`, the media type is `application/json`, and the body is the one the same request gives with `format=json`, with the reason id `multi-provider-api`

#### Scenario: Unknown format

- **WHEN** a client requests a draft with `format=toml`
- **THEN** the response status is `400` with a problem document naming `format`

### Requirement: Snapshot header is not for the plugin

`X-Target-Snapshot` SHALL be a convenience for a client that calls the service directly. The
Backstage proxy removes the response headers it does not list, this one included: the plugin
MUST NOT depend on it, and the snapshot id of a YAML body is the `origin.snapshotId` the
proposal itself holds.

#### Scenario: YAML body names its own snapshot

- **GIVEN** the service serves a snapshot of `workload-hints`
- **WHEN** a client requests the draft of `hub-selector` with `format=yaml` and reads the body alone, without any header
- **THEN** `origin.snapshotId` of the body is the id of the served snapshot

### Requirement: Package endpoint

`GET /api/v1/proposal/package?id=<id>` SHALL return the Litmus package of a complete stored
proposal as one JSON document: the proposal id and digest, the tool version, the Litmus version,
and `files`, each with its path in the package, its SHA-256 and its text. The files SHALL be, byte for byte,
those `target proposal export` writes for the same file and allow-list. The service builds no
archive and writes nothing. An unknown id MUST return `404`.

#### Scenario: Package of the complete fixture

- **GIVEN** the service serves with the proposals directory `stored` and `kind-test` allowed
- **WHEN** a client requests `GET /api/v1/proposal/package?id=<id of complete>`
- **THEN** `files` holds `README.md`, `package.json`, `manifests/chaosengine.yaml` and `manifests/chaosexperiment-pod-delete.yaml`, each named by its path in the package, and the text of each equals the file of the golden package of `complete`

#### Scenario: Hashes in the document

- **WHEN** the SHA-256 of each `text` is computed by the client
- **THEN** it equals the `sha256` given beside it

#### Scenario: Unknown id

- **WHEN** a client requests the package of an id no stored file carries
- **THEN** the response status is `404` with a problem document

### Requirement: Service allow-list cannot be widened by a request

The service SHALL export with the allow-list of environments given at start by its operator,
empty by default. No parameter, header or path of a request SHALL add an environment to it or
name the environment to export for: a stored proposal whose environment is off the list is
answered with the refusal `environment-not-allowed`.

#### Scenario: Default service

- **GIVEN** the service started with the proposals directory `stored` and no allowed environment
- **WHEN** a client requests the package of `complete`
- **THEN** the outcome is `refusal` with reason `environment-not-allowed`

#### Scenario: Parameter ignored

- **GIVEN** the same service
- **WHEN** a client requests the package of `complete` with `environment=kind-test` or `allowEnvironment=kind-test` in the query
- **THEN** the parameter is ignored, as every unknown parameter is, and the answer is the same refusal

### Requirement: Results endpoint

`GET /api/v1/results?proposal=<id>` SHALL return the result documents of the proposals
directory that name that id, each with its file name and whether it was made for the digest of
the stored proposal or for another version, in the order `execution-results` defines. An id
with no result returns an empty list; a missing `proposal` parameter MUST return `400`.

#### Scenario: Results of the complete fixture

- **GIVEN** the service serves with the proposals directory `stored`
- **WHEN** a client requests `GET /api/v1/results?proposal=<id of complete>`
- **THEN** the list holds two results, one of this version and one of another version, each with its reading

#### Scenario: No result

- **WHEN** a client requests the results of `one-inferred`
- **THEN** the response status is `200` with an empty list

### Requirement: Proposals directory is optional and only read

The service SHALL read stored proposals and results from the directory given at start, and
SHALL never create, change, lock or remove a file in it; the data directory stays its only
writable path. Started without one, `proposals` and `results` SHALL answer an empty list that
says no proposals directory is configured, `proposal?id=` and `proposal/package` `404`, and
drafts are still answered. A change in the directory is visible without a restart.

#### Scenario: No directory configured

- **GIVEN** the service started without a proposals directory
- **WHEN** a client requests `GET /api/v1/proposals`
- **THEN** the response status is `200`, the list is empty, and the body says no proposals directory is configured

#### Scenario: Directory mounted read-only

- **GIVEN** the container of the service with the proposals directory mounted read-only
- **WHEN** every proposal route is requested
- **THEN** every answer is the one given with a writable mount, and no write to the directory was attempted and refused

#### Scenario: File added while serving

- **GIVEN** the service serving the directory `stored`
- **WHEN** a result file is added beside `one-inferred` and `results` is requested for it
- **THEN** the new result is listed

### Requirement: Proposal schema in the OpenAPI document

The OpenAPI document SHALL describe the four proposal routes with their parameters, the draft
and refusal bodies, the status facts, the package document and the result document. Its
description of the proposal SHALL be the one of the published JSON Schema of
`experiment-proposal-contract`: a difference between the two MUST fail the verification suite.

#### Scenario: Routes documented

- **WHEN** a client reads `GET /api/v1/openapi.json`
- **THEN** it holds `proposals`, `proposal`, `proposal/package` and `results`, each with a `get` operation and no other method

#### Scenario: One description of the proposal

- **WHEN** the verification suite compares the proposal definitions of the OpenAPI document with those of the committed schema file
- **THEN** they are equal, and the suite fails once a field of the contract changes in one and not in the other

### Requirement: Proposal commands and routes give one document

For the same snapshot, configuration, proposals directory and query, the `--format json` output
of `target proposal draft` and of `target proposal status` and the JSON bodies of the draft
route and of `proposals` SHALL be the same documents, `snapshot.lastSeenAt` apart. The files of
the package route are the files `target proposal export` writes.

#### Scenario: Draft from the command and from the service

- **GIVEN** a data directory holding one snapshot of `workload-hints`, and the service serving it without refresh
- **WHEN** the draft of `hub-selector` is obtained from the command in `json` and from the service
- **THEN** the two are the same JSON document, envelope included, `snapshot.lastSeenAt` apart

#### Scenario: Status from the command and from the service

- **GIVEN** the same data directory and the proposals directory `stored`
- **WHEN** `target proposal status stored --format json` runs and a client requests `GET /api/v1/proposals`
- **THEN** the two are the same JSON document, `snapshot.lastSeenAt` apart
