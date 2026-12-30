# catalog-ingestion Specification

## Purpose

Read entities from the Backstage catalog API, or from files, completely and safely: read-only,
with a restricted token that never leaks, and with failures that never pass for an empty catalog.

## Requirements

### Requirement: Cursor pagination to exhaustion

`target ingest` SHALL read the catalog through `GET /api/catalog/entities/by-query`, requesting pages of 500 entities with no ordering field, and SHALL follow the returned cursor until a page carries no next cursor. The field selection MUST be repeated on every page. The total announced by the catalog MUST NOT be used as a completeness check.

#### Scenario: Catalog served in small pages

- **GIVEN** a mock catalog serving the `linear-chain` fixture two entities per page
- **WHEN** `target ingest` runs against it
- **THEN** every entity of the fixture of an ingested kind is read
- **AND** every request after the first carries the cursor of the previous page and the same field selection

#### Scenario: Announced total is wrong

- **GIVEN** a mock catalog serving the `star` fixture whose announced total is lower than the number of entities it returns
- **WHEN** `target ingest` runs against it
- **THEN** ingestion continues until no next cursor is returned and reads every entity

### Requirement: Entity deduplication by ref

The ingest SHALL treat two fetched entities with the same entity ref (`kind:namespace/name`, lower case) as one entity, so that an entity returned on more than one page is handed to normalization exactly once.

#### Scenario: Entity repeated across pages

- **GIVEN** a mock catalog serving the `diamond` fixture that returns one entity on two different pages
- **WHEN** `target ingest` runs against it
- **THEN** the resulting snapshot has the same id as an ingest of `diamond` without the repetition

### Requirement: Two-pass fetch

The ingest SHALL make two passes over the catalog: a first pass fetching full entities of the ingested kinds, and a second pass fetching only kind, name, namespace and etag of all entities of every kind. The set of refs seen by the second pass SHALL be handed to normalization as the set of entities that exist, so that a relation to an entity of a kind that is not ingested is not reported as dangling.

#### Scenario: Relation to an entity of an ignored kind

- **GIVEN** a mock catalog serving the `relation-edge-cases` fixture, in which an entity has a relation to an existing entity of a kind that is not ingested
- **WHEN** `target ingest` runs against it
- **THEN** that relation is not recorded as a dangling relation
- **AND** the fixture's relation to an entity absent from the catalog is recorded as dangling

### Requirement: Drift detection between passes

The ingest SHALL compare the refs and etags of the first pass with those of the second pass. When they differ for an ingested kind, the ingest SHALL retry the whole fetch a bounded number of times; when the last attempt still differs, it SHALL produce the snapshot and record the drift in the snapshot metadata. An ingest without difference SHALL record that no drift was seen.

#### Scenario: Catalog changes once between the passes

- **GIVEN** a mock catalog serving the `star` fixture that changes one entity's etag between the passes of the first attempt only
- **WHEN** `target ingest` runs against it
- **THEN** the fetch is retried and the snapshot metadata records no drift

#### Scenario: Catalog keeps changing

- **GIVEN** a mock catalog that changes an entity's etag between the passes of every attempt
- **WHEN** `target ingest` runs against it
- **THEN** the ingest stops retrying after the bounded number of attempts, writes a snapshot and its metadata records drift

### Requirement: Zero-entity ingestion failure

An ingest from the catalog API that receives a successful response with no entity of an ingested kind SHALL fail with a non-zero exit status and a message saying that zero entities usually means a token without the `catalog.entity.read` permission. It MUST NOT write a snapshot and MUST NOT move the latest pointer.

#### Scenario: Token with the wrong permission

- **GIVEN** a mock catalog answering `200` with no items and a total of zero
- **WHEN** `target ingest` runs against it
- **THEN** the command exits non-zero and names the token permission as the likely cause
- **AND** the data directory holds the same snapshots and the same latest pointer as before

### Requirement: Authentication failure stops ingestion

A `401` or `403` response from the catalog SHALL fail the ingest at once, without retry, with a non-zero exit status and a message stating the status code. No snapshot is written.

#### Scenario: Rejected token

- **GIVEN** a mock catalog answering `401` to every request
- **WHEN** `target ingest` runs against it
- **THEN** exactly one request is made, the command exits non-zero and no snapshot is written

#### Scenario: Forbidden in the middle of paging

- **GIVEN** a mock catalog serving the `bridge` fixture that answers `403` on the second page
- **WHEN** `target ingest` runs against it
- **THEN** the command exits non-zero without retrying that page and no snapshot is written

### Requirement: Rate-limit retry honouring Retry-After

A `429` response SHALL be retried, waiting at least the duration given by its `Retry-After` header, up to a cap of 120 seconds, before the same request is sent again. A catalog that asks for longer is asked again after the cap. The number of retries SHALL be bounded; when it is exhausted the ingest fails with a non-zero exit status and writes no snapshot.

#### Scenario: One rate-limited page

- **GIVEN** a mock catalog serving the `shared-database` fixture that answers one request with `429` and `Retry-After: 1`
- **WHEN** `target ingest` runs against it
- **THEN** the same request is repeated no sooner than one second later
- **AND** the snapshot id equals that of an ingest of `shared-database` without rate limiting

### Requirement: Server-error retry with bounded backoff

A `5xx` response or a transport failure SHALL be retried with increasing delays, a bounded number of times. When the retries are exhausted the ingest SHALL fail with a non-zero exit status and write no snapshot.

#### Scenario: Transient server error

- **GIVEN** a mock catalog serving the `cycle` fixture that answers one request with `503`
- **WHEN** `target ingest` runs against it
- **THEN** the request is retried and the snapshot id equals that of an ingest of `cycle` without the error

#### Scenario: Persistent server error

- **GIVEN** a mock catalog answering `500` to every request
- **WHEN** `target ingest` runs against it
- **THEN** the number of requests is bounded, the command exits non-zero and the data directory is unchanged

### Requirement: Per-entity decoding

Entities SHALL be decoded one by one. An entity that cannot be decoded MUST NOT fail the ingest or discard the other entities of its page; it SHALL be reported as an undecodable-entity finding identifying it by its ref when the ref is readable, the recording of findings being owned by `canonical-graph-model`.

#### Scenario: One malformed entity in a page

- **GIVEN** a mock catalog serving the `diamond` fixture plus one entity whose `spec` is not an object
- **WHEN** `target ingest` runs against it
- **THEN** the snapshot contains every node of `diamond`
- **AND** it contains exactly one undecodable-entity finding

### Requirement: Ingested entity kinds

The ingest SHALL take entities of kinds Component, API, Resource, System, Domain and Group, and a User only when it is referenced as an owner. Entities of every other kind SHALL be counted per kind and otherwise ignored. The snapshot metadata SHALL list the kinds ingested.

#### Scenario: Unreferenced user and unknown kind

- **GIVEN** a mock catalog serving the `disconnected` fixture plus a `User` that owns nothing and a `Location` entity
- **WHEN** `target ingest` runs against it
- **THEN** neither entity becomes a node, and the per-kind counts include one `Location`

#### Scenario: User that owns a component

- **GIVEN** the fixture `relation-edge-cases`, in which a Component is `ownedBy` a `User`
- **WHEN** it is ingested
- **THEN** that user is taken into the snapshot

### Requirement: Catalog token taken from the environment only

The catalog token SHALL be read from the `TARGET_CATALOG_TOKEN` environment variable and from no command-line flag or file. An ingest from the catalog API without it SHALL fail before any request is sent, with a message naming the variable.

#### Scenario: Token missing

- **GIVEN** `TARGET_CATALOG_TOKEN` is unset
- **WHEN** `target ingest` runs with a catalog URL
- **THEN** the command exits non-zero, names `TARGET_CATALOG_TOKEN` and the mock catalog has received no request

### Requirement: Catalog token never logged or stored

The value of the catalog token MUST NOT appear in standard output, standard error, logs at any verbosity, error messages, or any file of the data directory.

#### Scenario: Token absent from every output

- **GIVEN** a token with a recognizable value and a mock catalog serving `linear-chain` with one `500` response
- **WHEN** `target ingest` runs at the most verbose log level
- **THEN** the token value occurs in neither output stream nor in any byte of the data directory

#### Scenario: Token absent from a failure message

- **GIVEN** a mock catalog answering `401` with a body that echoes the request's authorization header
- **WHEN** `target ingest` runs against it
- **THEN** the token value occurs in no output

### Requirement: Catalog response bodies never logged

The body of a catalog error response and the payload of an entity MUST NOT be written to logs or error messages; a failure is described by request path, status code and attempt number only.

#### Scenario: Error body with a stack trace

- **GIVEN** a mock catalog answering `500` with a body containing a recognizable marker string
- **WHEN** `target ingest` runs against it at the most verbose log level
- **THEN** the marker occurs in no output and the status code `500` does

### Requirement: Read-only access confined to the configured catalog

The ingest SHALL send only `GET` requests, and only to the configured catalog URL. A redirect to another host MUST NOT be followed and SHALL fail the ingest.

#### Scenario: Only GET requests

- **GIVEN** a mock catalog serving `multi-path` that records the method of every request
- **WHEN** `target ingest` completes against it
- **THEN** every recorded request is a `GET` on the by-query endpoint

#### Scenario: Redirect to another host

- **GIVEN** a mock catalog answering with a redirect to a different host
- **WHEN** `target ingest` runs against it
- **THEN** the other host receives no request and the command exits non-zero

### Requirement: Offline ingestion from file

`target ingest --from-file <path>` SHALL load Backstage entity YAML, or a canonical graph file, with no network access and no catalog token, through the same normalization and snapshot steps as a catalog ingest. The same entities from file and from the catalog API, whatever its URL, SHALL give the same snapshot id; a file ingest records `file` as catalog URL in the metadata. An unreadable or unparseable path SHALL fail with a non-zero exit status and write no snapshot.

#### Scenario: Fixture from file equals fixture from the mock catalog

- **GIVEN** the entity YAML of `self-consumption` and a mock catalog serving the same entities
- **WHEN** it is ingested once with `--from-file` and once from the mock catalog
- **THEN** both commands print the same snapshot id
- **AND** the metadata of the first snapshot written records `file` as its catalog URL

#### Scenario: Canonical graph file

- **GIVEN** a canonical graph file holding the nodes and edges of `linear-chain`
- **WHEN** `target ingest --from-file` loads it
- **THEN** the snapshot has exactly those nodes and edges and no request is made

#### Scenario: Unparseable file

- **WHEN** `target ingest --from-file` is given a file that is neither entity YAML nor a canonical graph file
- **THEN** the command exits non-zero, names the file and writes no snapshot

### Requirement: Ingest outcome reporting

A successful `target ingest` SHALL print the snapshot id and exit with status zero. A failed ingest SHALL exit non-zero, state the cause on standard error, and leave the data directory's snapshots and latest pointer as they were.

#### Scenario: Successful ingest

- **WHEN** `target ingest --from-file` loads the `star` fixture
- **THEN** standard output contains the snapshot id and the exit status is zero

#### Scenario: Failure after a previous success

- **GIVEN** a data directory holding a snapshot of `star` as latest
- **WHEN** a later `target ingest` fails on a persistent `500`
- **THEN** `--snapshot latest` still selects the `star` snapshot
