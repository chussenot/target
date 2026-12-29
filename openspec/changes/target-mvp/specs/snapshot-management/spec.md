## Purpose

Store each ingested catalog as an immutable, content-addressed snapshot file, and let every
command identify, select, list, retain and compare snapshots deterministically.

## ADDED Requirements

### Requirement: Content-derived snapshot id

A snapshot id SHALL be the SHA-256 of the canonical serialization of the snapshot's content part only: catalog URL, model schema version, nodes, edges, API definition records, findings and per-kind counts. The serialization SHALL follow RFC 8785, with every set-like array sorted by a named key. Content MUST hold no time and no floating-point value.

#### Scenario: Entity order does not change the id

- **GIVEN** the `diamond` fixture and a copy whose entities and relations are listed in a different order
- **WHEN** both are ingested with the same catalog URL
- **THEN** both ingests print the same snapshot id

#### Scenario: A model change gives a new id

- **GIVEN** a snapshot of `linear-chain`
- **WHEN** `linear-chain` with one dependency removed is ingested
- **THEN** the printed id differs from the first

### Requirement: Raw entities and metadata outside the id

A snapshot SHALL carry, apart from its content, the raw catalog entity of each node and a metadata part (ingestion time, tool version, kinds ingested, drift). Neither part SHALL influence the id, and no analysis SHALL read the raw part. A change limited to fields outside the canonical model, such as `uid`, `etag`, annotations or relation order, MUST NOT change the id.

#### Scenario: Volatile fields change

- **GIVEN** a snapshot of `shared-database`
- **WHEN** the same fixture is ingested again with a different `uid`, `etag` and an added annotation on every entity
- **THEN** the printed id is the same and the data directory still holds one snapshot

#### Scenario: Stored raw entity carries no definition text

- **GIVEN** the `api-definitions` fixture
- **WHEN** it is ingested
- **THEN** no raw entity in the stored snapshot contains a `spec.definition` value

### Requirement: Idempotent ingestion

Ingesting an unchanged catalog again SHALL yield the same snapshot id and MUST NOT create a second snapshot or duplicate any node or edge.

#### Scenario: Two runs on the same fixture

- **GIVEN** an empty data directory
- **WHEN** `target ingest` runs twice on a mock catalog serving `multi-path` in small pages
- **THEN** both runs print the same id and the snapshot listing has one entry

### Requirement: Snapshot immutability

A stored snapshot SHALL never be rewritten: when an ingest produces an id that already exists, the stored file stays byte-identical, including its raw part and its first ingestion time. No command, what-if included, SHALL modify a stored snapshot.

#### Scenario: Re-ingest leaves the file untouched

- **GIVEN** a stored snapshot of `bridge`
- **WHEN** `bridge` is ingested again later
- **THEN** the snapshot file is byte-identical to what it was and its first-ingested time is unchanged

#### Scenario: Analysis commands leave the file untouched

- **GIVEN** a stored snapshot of `bridge`
- **WHEN** `target whatif`, `target targets` and `target diff` run on it
- **THEN** the snapshot file is byte-identical to what it was

### Requirement: Last-seen time per snapshot

The store SHALL keep, for each snapshot id and outside the snapshot file, the time of the most recent ingest that produced that id. A snapshot's first-ingested time SHALL mean first seen; freshness SHALL be read from last seen.

#### Scenario: Unchanged catalog ingested later

- **GIVEN** a snapshot of `star` ingested at time T1
- **WHEN** `star` is ingested again at a later time T2
- **THEN** the listing shows that id with first-ingested T1 and last-seen T2

### Requirement: Atomic snapshot write

A snapshot SHALL be written under a temporary name and renamed to its final name only when complete, so that a reader or an interrupted ingest never exposes a partial snapshot under an id. Leftover temporary files MUST NOT be listed or selectable as snapshots.

#### Scenario: Interrupted write

- **GIVEN** a data directory containing a leftover temporary file from an interrupted ingest
- **WHEN** snapshots are listed and `--snapshot latest` is resolved
- **THEN** the temporary file appears in neither, and the previous latest snapshot is selected

### Requirement: Latest pointer

The store SHALL keep a `latest` pointer naming the id produced by the most recent successful ingest, moved only after that snapshot is completely stored. An ingest that reproduces an older id SHALL move the pointer to that id.

#### Scenario: Pointer follows the last successful ingest

- **GIVEN** `star` then `cycle` ingested into one data directory
- **WHEN** `--snapshot latest` is resolved
- **THEN** it selects the `cycle` snapshot

#### Scenario: Catalog returns to an earlier state

- **GIVEN** `star`, then `cycle`, then `star` ingested into one data directory
- **WHEN** `--snapshot latest` is resolved
- **THEN** it selects the `star` snapshot and the listing has two entries

### Requirement: Snapshot selection by id, latest or path

Every command that reads a snapshot SHALL accept `--snapshot` with a full id, the word `latest`, or a path to a snapshot file, and SHALL default to `latest`. A value that matches no snapshot, or `latest` in an empty data directory, SHALL fail with a non-zero exit status and a message naming the value. The output SHALL state the id of the snapshot used.

#### Scenario: Selection by id

- **GIVEN** snapshots of `star` and `cycle`, `cycle` being latest
- **WHEN** `target coverage --snapshot <id of star>` runs
- **THEN** the output states the id of the `star` snapshot

#### Scenario: Selection by path

- **GIVEN** a snapshot file of `star` copied outside the data directory
- **WHEN** `target coverage --snapshot <that path>` runs with an empty data directory
- **THEN** the output states the same id as the original snapshot

#### Scenario: Unknown id

- **WHEN** `target coverage --snapshot` is given an id that is not stored
- **THEN** the command exits non-zero and names the id

### Requirement: Data directory

All snapshot files, the latest pointer and the last-seen times SHALL live in one data directory, set by `--data-dir` or by configuration, and the tool SHALL write nowhere else. A data directory that does not exist SHALL be created by `ingest`; one that cannot be written SHALL fail the ingest with a message naming it.

#### Scenario: Two data directories are independent

- **GIVEN** `star` ingested with `--data-dir A`
- **WHEN** snapshots are listed with `--data-dir B`
- **THEN** the listing is empty

#### Scenario: Read-only data directory

- **WHEN** `target ingest` runs with a data directory it cannot write to
- **THEN** the command exits non-zero and names the directory

### Requirement: Snapshot listing

The store SHALL list its snapshots with, for each, id, first-ingested time, last-seen time, tool version, node and edge counts, whether drift was recorded, and whether it is the latest. The list SHALL be ordered by last-seen time, newest first, ties broken by id.

#### Scenario: Listing two snapshots

- **GIVEN** `star` then `cycle` ingested into one data directory
- **WHEN** the snapshots are listed
- **THEN** two entries are returned, `cycle` first and marked latest, each with its id and both times

### Requirement: Retention of the newest snapshots

After a successful ingest the store SHALL keep the newest `N` snapshots by last-seen time, `N` being configurable with a default of 30, and SHALL delete the others together with their last-seen records. The snapshot named by the latest pointer and any pinned id MUST NOT be deleted.

#### Scenario: Oldest snapshot removed

- **GIVEN** retention set to 2 and snapshots of `star` and `cycle` in the data directory
- **WHEN** `diamond` is ingested
- **THEN** the listing holds `diamond` and `cycle`, and selecting the id of `star` fails as unknown

#### Scenario: Default retention

- **GIVEN** no retention setting and 30 stored snapshots
- **WHEN** a catalog with a new id is ingested
- **THEN** the listing holds 30 snapshots including the new one

### Requirement: Snapshot diff as set arithmetic

`target diff <snapshot-a> <snapshot-b>` SHALL report, by set difference on ids, the nodes and edges present only in A (removed) and only in B (added), each list sorted by id, together with both snapshot ids. Each argument SHALL accept an id, `latest` or a path. The same pair SHALL give byte-identical output on every run.

#### Scenario: One dependency added

- **GIVEN** a snapshot A of `linear-chain` and a snapshot B of `linear-chain` plus one component that depends on the head of the chain
- **WHEN** `target diff A B` runs
- **THEN** it reports one added node, one added edge, and no removed node or edge

#### Scenario: Arguments swapped

- **GIVEN** the same snapshots A and B
- **WHEN** `target diff B A` runs
- **THEN** the added and removed lists are those of `target diff A B` exchanged

#### Scenario: Snapshot compared with itself

- **WHEN** `target diff` is given the same snapshot twice
- **THEN** every list is empty and the exit status is zero

### Requirement: Diff reports changed records

For a node or edge id present in both snapshots whose canonical record differs, the diff SHALL list the id as changed with the names of the fields that differ, so that two snapshots with different ids never produce an empty diff of nodes, edges, definitions and findings taken together.

#### Scenario: Owner changed

- **GIVEN** a snapshot A of `star` and a snapshot B of `star` in which the hub's owner is another group
- **WHEN** `target diff A B` runs
- **THEN** the hub's node id is listed as changed with the field `owner`, and no node is listed as added or removed

### Requirement: Snapshot sufficient for offline analysis

A stored snapshot SHALL contain everything needed to reproduce every analysis and dossier, so that any command reading a snapshot makes no request to the catalog and needs no catalog token.

#### Scenario: Analysis without network or token

- **GIVEN** a stored snapshot of `shared-database`, no `TARGET_CATALOG_TOKEN` and no reachable catalog
- **WHEN** `target targets` and `target dossier` run on it
- **THEN** both succeed and their output is byte-identical to a run made right after the ingest
