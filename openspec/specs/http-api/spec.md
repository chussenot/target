# http-api Specification

## Purpose

The read-only HTTP service that exposes snapshots, coverage, targets, dossiers, graph queries and
what-if results computed by the other capabilities, with its authentication, refresh loop,
error format and published contract.

## Requirements

### Requirement: Read-only GET endpoint set

The service SHALL expose exactly these routes, all by GET: `/healthz`, `/readyz`, and under
`/api/v1`: `snapshots`, `snapshots/diff`, `coverage`, `targets`, `dossier`, `graph/neighborhood`,
`graph/path`, `graph/overview`, `whatif`, `openapi.json`. Entity refs, edge ids and snapshot ids
SHALL travel as query parameters, never as path segments. A request with any other method MUST
be refused with `405` and MUST change no state.

#### Scenario: Entity ref passed as a query parameter

- **GIVEN** the service serves a snapshot of `linear-chain`
- **WHEN** a client sends `GET /api/v1/dossier?ref=<ref of a node of the chain>` with the ref percent-encoded in the query string
- **THEN** the response status is `200` and the `target` section of the dossier describes that node

#### Scenario: Write method refused

- **GIVEN** the service serves a snapshot of `star`
- **WHEN** a client sends `POST`, `PUT`, `PATCH` or `DELETE` to `/api/v1/whatif`
- **THEN** the response status is `405` for each of the four methods
- **AND** the list returned by `GET /api/v1/snapshots` is the same before and after

### Requirement: Response envelope

A successful JSON response under `/api/v1` SHALL carry `snapshot` with `id`, `firstIngestedAt`,
`lastSeenAt` and `toolVersion`, `analysis` with `excludedTypes`, `excludedCounts` and
`thresholds`, and its payload, an object or a list, under `data`; the envelope is the same on
every such endpoint for one snapshot. Exceptions: `openapi.json`; the dossier, whose sections
stand beside `snapshot` and `analysis` without `data`; the diff, which compares two snapshots
and names them `from` and `to`.

#### Scenario: Envelope states what was excluded

- **GIVEN** the service serves a snapshot of `library-pass-through` with the default configuration
- **WHEN** a client requests `GET /api/v1/targets`
- **THEN** `analysis.excludedTypes` contains `library` and `analysis.excludedCounts` reports at least one excluded component
- **AND** `snapshot.id`, `snapshot.firstIngestedAt`, `snapshot.lastSeenAt` and `snapshot.toolVersion` are present

#### Scenario: Same envelope across endpoints

- **GIVEN** the service serves one snapshot of `diamond` and no refresh happens
- **WHEN** a client requests `coverage`, `targets` and `graph/overview`
- **THEN** the three responses carry identical `snapshot` and `analysis` objects

### Requirement: Snapshot pinning

Every `/api/v1` data endpoint SHALL accept an optional `snapshot=<id>` parameter and answer from
that snapshot. The service SHALL keep the analysis of the current and of the previous snapshot
available, so that requests pinned to the previous id still succeed after one refresh. Without
the parameter the current snapshot is used. A pinned id that the service no longer holds MUST
return `404` as a problem document.

#### Scenario: Pinned view survives one refresh

- **GIVEN** a client received snapshot id `A` and a refresh has since made snapshot `B` current
- **WHEN** the client requests `GET /api/v1/targets?snapshot=A`
- **THEN** the response status is `200` and `snapshot.id` is `A`
- **AND** the same request without `snapshot` returns `snapshot.id` equal to `B`

#### Scenario: Unknown snapshot id

- **WHEN** a client requests `GET /api/v1/coverage?snapshot=<an id that was never ingested>`
- **THEN** the response status is `404` with a problem document

### Requirement: Cursor pagination bound to a snapshot

List endpoints SHALL accept `limit` (default 50, maximum 500) and an opaque `cursor`. A response
with more items SHALL carry a next cursor; following cursors to the end SHALL return every item
exactly once, in the requested order. A cursor is bound to the snapshot it was issued for: used
when that snapshot is no longer held in memory it MUST return `410 Gone`. A `limit` outside 1
to 500 or a malformed cursor MUST return `400`.

#### Scenario: Paging through the large fixture

- **GIVEN** the service serves a snapshot of `generated-large`
- **WHEN** a client requests `GET /api/v1/targets?limit=500` and follows each next cursor until none is returned
- **THEN** every page holds at most 500 items and all pages carry the same `snapshot.id`
- **AND** the concatenated pages contain each target once, in the same order as a client paging with `limit=50`

#### Scenario: Default limit

- **GIVEN** the service serves a snapshot of `generated-large`
- **WHEN** a client requests `GET /api/v1/targets` without `limit`
- **THEN** `data.targets` holds 50 rows and `data.nextCursor` is present

#### Scenario: Cursor of an evicted snapshot

- **GIVEN** a cursor issued for snapshot `A`, and two refreshes that each produced a new snapshot
- **WHEN** the client uses that cursor
- **THEN** the response status is `410` with a problem document

#### Scenario: Limit above the maximum

- **WHEN** a client requests `GET /api/v1/targets?limit=501`
- **THEN** the response status is `400` with a problem document naming `limit`

### Requirement: Target sorting with deterministic ties

`GET /api/v1/targets` SHALL accept `sort=<dimension>`, where a leading `-` means descending, over
the dimensions published in the OpenAPI document. Items with equal values SHALL be ordered by
entity ref ascending, whatever the direction. An unknown dimension MUST return `400`. The
ranking dimensions themselves are owned by graph-analytics.

#### Scenario: Ties ordered by entity ref

- **GIVEN** the service serves a snapshot of `star`, whose leaves have equal metric values
- **WHEN** a client requests targets sorted by blast radius, descending
- **THEN** the hub precedes the leaves and the leaves appear in ascending entity ref order

#### Scenario: Unknown sort dimension

- **WHEN** a client requests `GET /api/v1/targets?sort=score`
- **THEN** the response status is `400` with a problem document naming `sort`

#### Scenario: Repeated request is byte-identical

- **GIVEN** the service serves one snapshot of `multi-path` and no refresh happens
- **WHEN** a client sends the same sorted `targets` request twice
- **THEN** the two response bodies are byte-identical

### Requirement: Target facet filters

`GET /api/v1/targets` SHALL accept the filters `kind`, `system`, `domain`, `owner`, `label` and
`q`, a case-insensitive substring of the entity name or title. Several filters combine conjunctively. Filtering SHALL only select rows: the metric values, ranks
and populations of a returned target MUST be those computed on the whole snapshot. A filter
value that matches nothing returns `200` with an empty list.

#### Scenario: Filter does not change values

- **GIVEN** the service serves a snapshot of `shared-database`
- **WHEN** a client requests targets with `kind=resource` and then without any filter
- **THEN** the shared database appears in both responses with identical metric values and ranks
- **AND** the filtered response contains only Resource targets

#### Scenario: Filter matching nothing

- **WHEN** a client requests `GET /api/v1/targets?owner=<a ref that owns nothing>`
- **THEN** the response status is `200` and `data.targets` is an empty list

### Requirement: Targets page and facets

A `targets` page SHALL carry no edge list: the labels of a dependency edge are read from the
dossier of either end. Its `groups` SHALL be only the cycles and islands that the labels of its
rows cite, each with its size and a sample of its members. Every page SHALL carry `facets`: for
kind, system, domain, owner and label, each value with the number of targets of the whole
snapshot that have it, whatever the filters, computed once per snapshot. The command output
keeps the edges and every member.

#### Scenario: Small page of the large fixture

- **GIVEN** the service serves a snapshot of `generated-large`
- **WHEN** a client requests `GET /api/v1/targets?limit=5`
- **THEN** the body is under 100 kB and `data` has no `edges` member
- **AND** every group of `data.groups` is cited by a label of one of the five rows, every group they cite is there, and none lists more members than a sample holds

#### Scenario: Facets count the whole snapshot

- **GIVEN** the service serves a snapshot of `shared-database`
- **WHEN** a client requests targets with `kind=resource` and then without any filter
- **THEN** both responses carry the same `data.facets`, with values for kind, system, domain, owner and label
- **AND** the counts of the kind facet add up to `data.total`, and `resource` counts the rows of the filtered response

#### Scenario: Group members are sampled

- **GIVEN** the service serves a snapshot of `cycle`
- **WHEN** a client requests `GET /api/v1/targets`
- **THEN** the group of the cycle carries its exact size and, as its members, a total equal to that size and the first refs in order

### Requirement: Neighborhood cap and truncation marker

`GET /api/v1/graph/neighborhood` SHALL accept `ref`, `depth` (1 to 3), `direction` and `classes`,
and return at most 500 elements, nodes plus edges. When the cap or the depth leaves neighbors
out, the response SHALL carry `truncated: true` and, for each returned node with omitted
neighbors, a `hiddenNeighbors` count. Otherwise `truncated` is `false`. A `depth` outside 1 to 3
MUST return `400`. The selection of what is returned SHALL be deterministic.

#### Scenario: Small neighborhood returned whole

- **GIVEN** the service serves a snapshot of `star`
- **WHEN** a client requests the neighborhood of the hub with `depth=1`
- **THEN** every node that requires the hub and each connecting edge is returned
- **AND** `truncated` is `false` and no node reports hidden neighbors

#### Scenario: Capped neighborhood on the large fixture

- **GIVEN** the service serves a snapshot of `generated-large`
- **WHEN** a client requests the `depth=3` neighborhood of the target with the highest fan-in
- **THEN** nodes plus edges number at most 500 and `truncated` is `true`
- **AND** at least one node carries a `hiddenNeighbors` count greater than zero
- **AND** a second identical request returns a byte-identical body

#### Scenario: Depth above the maximum

- **WHEN** a client requests a neighborhood with `depth=4`
- **THEN** the response status is `400` with a problem document naming `depth`

### Requirement: What-if request limits

`GET /api/v1/whatif` SHALL accept repeated `remove` and `removeEdge` parameters, at most 50
values in total, and `recomputeBetweenness`, and MUST return `400` above that or when none is given. Concurrent what-if
computations SHALL be bounded: a request over the bound MUST get a `503` problem document
with `Retry-After`. An absent ref or edge id returns `404`; one outside the
dependency projection returns `400` with the reason. The result is owned by graph-analytics.

#### Scenario: Too many removals

- **WHEN** a client requests `whatif` with 51 `remove` values
- **THEN** the response status is `400` with a problem document

#### Scenario: Over the concurrency bound

- **GIVEN** the service serves a snapshot of `bridge` with the what-if concurrency bound set to 1, and one what-if computation is held in progress
- **WHEN** a second client requests `whatif`
- **THEN** the response status is `503` with a problem document and a `Retry-After` header
- **AND** the first request still completes with `200`

#### Scenario: Removal outside the dependency projection

- **GIVEN** the service serves a snapshot of `shared-database`
- **WHEN** a client requests `whatif` with `remove` set to the ref of a Group that owns an entity
- **THEN** the response status is `400` and the problem detail says the entity is not in the dependency projection

#### Scenario: Snapshot unchanged by what-if

- **GIVEN** the service serves a snapshot of `bridge`
- **WHEN** a client requests `whatif` removing the bridge edge, then requests `targets`
- **THEN** both responses carry the same `snapshot.id` and the `targets` body equals the one returned before the what-if request

### Requirement: Snapshot list endpoint

`GET /api/v1/snapshots` SHALL return the snapshots of the data directory, each with the fields
of the listing owned by snapshot-management (id, first-ingested and last-seen times, tool
version, node and edge counts, drift, latest), newest last-seen first, and SHALL mark the one
the service currently serves. It MUST return nothing from inside a snapshot.

#### Scenario: Two stored snapshots

- **GIVEN** a data directory in which `star` then `cycle` were ingested, and the service serves it
- **WHEN** a client requests `GET /api/v1/snapshots`
- **THEN** `data` holds two entries, the `cycle` snapshot first, marked latest and currently served, each with its id and both times

### Requirement: Snapshot diff endpoint

`GET /api/v1/snapshots/diff?from=<id>&to=<id>` SHALL return the diff document owned by
snapshot-management: the two stored snapshots under `from`, the older side, and `to`, and under
`data` the added, removed and changed nodes and edges. It compares two snapshots, so it carries
no `snapshot` and no `analysis` member. A missing parameter MUST return `400` and an id that is
not stored `404`. The same pair SHALL give a byte-identical body on every request.

#### Scenario: One dependency added

- **GIVEN** stored snapshots `A` of `linear-chain` and `B` of `linear-chain` plus one component that depends on `a`
- **WHEN** a client requests `GET /api/v1/snapshots/diff?from=A&to=B`
- **THEN** the body names both ids under `from` and `to`, and `data` reports one added node, one added edge and nothing removed or changed

#### Scenario: Unknown side

- **GIVEN** a stored snapshot `A` of `linear-chain`
- **WHEN** a client requests the diff from `A` to an id that is not stored, and then without `to`
- **THEN** the first response is `404` and the second `400`, both problem documents

### Requirement: Dependency path endpoint

`GET /api/v1/graph/path?from=<ref>&to=<ref>` SHALL return the shortest dependency path owned by
graph-analytics that follows requires-edges from `from` to `to`: `from` requires `to` along it.
When `to` cannot be reached the response MUST be `200` with `found: false` and the statement
"no declared dependency path", never `404`, and MUST NOT offer the reverse direction. A ref
absent from the snapshot returns `404`.

#### Scenario: Path along the chain

- **GIVEN** the service serves a snapshot of `linear-chain`, where `a → b → c → d`
- **WHEN** a client requests the path from `a` to `d`
- **THEN** the response is `200` with `found: true`, the nodes `a`, `b`, `c`, `d` in that order and their three edge ids

#### Scenario: Against the arrow

- **GIVEN** the service serves a snapshot of `linear-chain`
- **WHEN** a client requests the path from `d` to `a`
- **THEN** the response is `200` with `found: false`, no node list and the statement "no declared dependency path"

### Requirement: Overview aggregated by system and domain

`GET /api/v1/graph/overview` SHALL return the dependency projection aggregated twice, by system
and by domain: for each group the count of unmasked nodes, and for each ordered pair of
different groups the count of dependency edges from one to the other. Entities that declare no
system, or whose system has no domain, MUST form a group of their own, named as not declared.
Masked nodes and edges with a masked endpoint are left out and counted in the envelope.

#### Scenario: Shared database by system

- **GIVEN** the service serves a snapshot of `shared-database`
- **WHEN** a client requests `GET /api/v1/graph/overview`
- **THEN** the system groups are `orders` 2 nodes, `payments` 1, `shipping` 1, `storefront` 1, `data` 1 and the group without system 4 (`extra-svc`, `extra-api`, `extra-p1`, `extra-p2`)
- **AND** the edge counts are `orders → data` 2, `payments → data` 1, `shipping → data` 1, `storefront → orders` 2, `storefront → payments` 1, `storefront → shipping` 1, and no other pair

#### Scenario: Shared database by domain

- **GIVEN** the service serves a snapshot of `shared-database`
- **WHEN** a client requests `GET /api/v1/graph/overview`
- **THEN** the domain groups are `retail` with 6 nodes and the group without domain with 4, and no edge joins the two

### Requirement: Dossier in Markdown over HTTP

`GET /api/v1/dossier` SHALL accept `format=json` (default) and `format=md`. With `format=md` the
body SHALL be the Markdown dossier owned by target-dossier, with media type `text/markdown`, and
the snapshot id SHALL travel in the response header `X-Target-Snapshot`. Any other value MUST
return `400`. Errors stay problem documents whatever the format asked.

#### Scenario: Markdown dossier of the shared database

- **GIVEN** the service serves a snapshot of `shared-database`
- **WHEN** a client requests `GET /api/v1/dossier?ref=resource:default/db&format=md`
- **THEN** the response is `200` with media type `text/markdown`, and `X-Target-Snapshot` holds the snapshot id
- **AND** the body is byte-identical to the output of `target dossier resource:default/db --format md` on the same snapshot

#### Scenario: Unknown format

- **GIVEN** the service serves a snapshot of `shared-database`
- **WHEN** a client requests the dossier of `db` with `format=pdf`
- **THEN** the response status is `400` with a problem document naming `format`

### Requirement: Dossier lists bounded over HTTP

`GET /api/v1/dossier` SHALL accept `listLimit`, 1 to 500, default 20; a value outside MUST
return `400`. In the JSON body every list that stands beside its count (ids, entities,
operations) SHALL hold at most that many items, the first in order, and its count SHALL stay
the exact size of the whole list. With `format=md`, `listLimit` is the list limit of the
command. The command output keeps whole lists.

#### Scenario: Hub dossier of the large fixture

- **GIVEN** the service serves a snapshot of `generated-large`
- **WHEN** a client requests the dossier of the target with the highest blast radius, without `listLimit`
- **THEN** the body is under 200 kB and no list beside a count holds more than 20 items
- **AND** every such count equals the one `target dossier --format json` prints for that target, whose lists are whole

#### Scenario: List limit chosen

- **GIVEN** the service serves a snapshot of `shared-database`
- **WHEN** a client requests the dossier of `db` with `listLimit=3`
- **THEN** `impact.direct.count` is 4 and `impact.direct.ids` holds the first 3 ids of the command output

#### Scenario: List limit outside its range

- **WHEN** a client requests a dossier with `listLimit=0` or `listLimit=501`
- **THEN** the response status is `400` with a problem document naming `listLimit`

### Requirement: CLI JSON and HTTP bodies are one document

For the same snapshot, configuration and query, the `--format json` output of a CLI command and
the JSON body of the matching endpoint SHALL be the same document: same field names, values and
order. This holds for `coverage`, `targets`, `dossier`, `whatif` and `diff`. The only
differences: HTTP alone carries `snapshot.lastSeenAt`; the `targets` members that "Targets page
and facets" names, where the row lists agree once HTTP holds them in one page; and the dossier
lists that `listLimit` cuts.

#### Scenario: Targets of the diamond

- **GIVEN** a data directory holding one snapshot of `diamond`, and the service serving it without refresh
- **WHEN** `target targets --format json` runs on that data directory and a client requests `GET /api/v1/targets`
- **THEN** the command output and the response body are the same JSON document, envelope included, apart from `snapshot.lastSeenAt` and from `data.facets`, `data.edges` and `data.groups`
- **AND** every group of the response is a group of the command output, with the same id, kind and size

#### Scenario: Dossier and what-if of the bridge

- **GIVEN** a data directory holding one snapshot of `bridge`, and the service serving it without refresh
- **WHEN** the dossier of `l1` and the what-if removing the edge `l1 → r1` are each obtained from the CLI in `json` and from the service
- **THEN** each pair is the same JSON document, `snapshot.lastSeenAt` apart

### Requirement: Single read-only container

The service SHALL run as one process, as a non-root user, on a read-only root filesystem,
writing only under its data directory, and SHALL expose `/healthz` and `/readyz` for probes. It
SHALL start with an empty data directory, and after a restart on a data directory that holds
snapshots it SHALL serve the latest stored one before any new ingest completes.

#### Scenario: Empty volume, then restart

- **GIVEN** the container started as a non-root user with a read-only root filesystem, its data directory on an empty volume, and a mock catalog serving `star`
- **WHEN** its first ingest succeeds
- **THEN** `/readyz` goes from `503` to `200` and `GET /api/v1/targets` returns the `star` snapshot
- **AND** after a restart on the same volume with the catalog unreachable, `/readyz` returns `200` and `targets` returns the same `snapshot.id`

#### Scenario: Nothing written outside the data directory

- **GIVEN** the same container after an ingest, a refresh and requests to every endpoint
- **WHEN** its filesystem is inspected
- **THEN** every file created or changed lies under the data directory, and no write to the root filesystem was attempted and refused

### Requirement: Problem JSON errors

Every error response under `/api/v1` SHALL be an RFC 9457 problem document with media type
`application/problem+json` and at least `type`, `title` and `status`. An unknown entity ref or
edge id MUST return `404`, an invalid or missing required parameter `400`, and a request before
the first snapshot is loaded `503`. A problem document MUST NOT contain a token, a stack trace or
a catalog response body.

#### Scenario: Unknown entity ref

- **GIVEN** the service serves a snapshot of `diamond`
- **WHEN** a client requests `GET /api/v1/dossier?ref=component:default/does-not-exist`
- **THEN** the response status is `404`, the media type is `application/problem+json` and `status` is `404`

#### Scenario: Missing required parameter

- **WHEN** a client requests `GET /api/v1/graph/path?from=<a valid ref>` without `to`
- **THEN** the response status is `400` with a problem document naming `to`

#### Scenario: No snapshot yet

- **GIVEN** the service has started and no snapshot is loaded
- **WHEN** a client requests `GET /api/v1/targets`
- **THEN** the response status is `503` with a problem document

### Requirement: Health and readiness probes

`GET /healthz` SHALL return `200` whenever the process serves requests. `GET /readyz` SHALL
return `503` until a snapshot and its analysis are loaded, and `200` afterwards, including while
a later refresh fails. Both MUST answer without a token and MUST expose nothing but a status:
no snapshot id, version, count or configuration.

#### Scenario: Not ready before the first snapshot

- **GIVEN** the service started with an empty data directory and the catalog is unreachable
- **WHEN** a client requests `/healthz` and `/readyz` without a token
- **THEN** `/healthz` returns `200` and `/readyz` returns `503`

#### Scenario: Ready once a snapshot is loaded

- **GIVEN** an API token is configured and a snapshot of `linear-chain` is loaded
- **WHEN** a client requests `/readyz` without a token
- **THEN** the response status is `200` and the body holds a status value only

### Requirement: Bearer token authentication

When an API token is configured, every request under `/api/` SHALL be refused with `401` unless
it carries `Authorization: Bearer <token>` with exactly that token. The refusal MUST happen
before any analysis work, MUST NOT reveal whether a ref or snapshot exists, and MUST NOT echo the
presented value. The OpenAPI document is under `/api/` and is protected in the same way.

#### Scenario: Missing token

- **GIVEN** the service runs with an API token configured
- **WHEN** a client requests `GET /api/v1/targets` without an `Authorization` header
- **THEN** the response status is `401` with a problem document and no `data`

#### Scenario: Wrong token

- **GIVEN** the service runs with an API token configured
- **WHEN** a client requests `GET /api/v1/dossier?ref=component:default/does-not-exist` with a different bearer value
- **THEN** the response status is `401`, not `404`, and the body does not contain the presented value

#### Scenario: Correct token

- **GIVEN** the service runs with an API token configured and serves a snapshot of `star`
- **WHEN** a client requests `GET /api/v1/targets` with the configured bearer token
- **THEN** the response status is `200`

### Requirement: Loopback-only without a token

Without a configured API token, the service SHALL refuse to start when asked to listen on any
address that is not a loopback address, exit with a non-zero status and say why. The default
listen address SHALL be loopback. With no token and a loopback address, `/api/` requests are
served without authentication.

#### Scenario: Non-loopback bind without token

- **GIVEN** no API token is configured
- **WHEN** the service is started with listen address `0.0.0.0:8080`
- **THEN** it exits with a non-zero status, opens no listening socket and prints that a token is required to listen beyond loopback

#### Scenario: Loopback bind without token

- **GIVEN** no API token is configured and no listen address is given
- **WHEN** the service is started on a snapshot of `diamond`
- **THEN** it listens on a loopback address only and `GET /api/v1/targets` returns `200` without a token

### Requirement: Refresh keeps the previous snapshot on failure

The service SHALL re-ingest the catalog on a configured interval, never running two refreshes at
once. A successful refresh SHALL compute the new analysis off the request path and replace the
current one atomically: every response is consistent with exactly one snapshot. When a refresh
fails, the service MUST keep serving the previous snapshot unchanged and log the reason.
Ingestion itself is owned by catalog-ingestion.

#### Scenario: Catalog fails during refresh

- **GIVEN** the service serves snapshot `A` and the catalog then answers `500` to every request
- **WHEN** a refresh runs
- **THEN** `GET /api/v1/targets` still returns `200` with `snapshot.id` equal to `A` and `/readyz` returns `200`
- **AND** a log record states that the refresh failed and that the previous snapshot was kept

#### Scenario: Unchanged catalog

- **GIVEN** the service serves snapshot `A` and the catalog content has not changed
- **WHEN** a refresh succeeds
- **THEN** `snapshot.id` is still `A` and `snapshot.lastSeenAt` is not earlier than before

#### Scenario: Changed catalog

- **GIVEN** the service serves snapshot `A` of `linear-chain` and one entity is then added to the catalog
- **WHEN** a refresh succeeds
- **THEN** unpinned requests return a different `snapshot.id` and the new entity
- **AND** no response mixes the envelope of one snapshot with the data of another

#### Scenario: Refresh still running at the next interval

- **GIVEN** a refresh that takes longer than the interval
- **WHEN** the next interval elapses
- **THEN** no second refresh starts until the first has ended

### Requirement: Refresh collapse guard

A refresh that returns zero entities, or whose entity count falls below the configured share of
the previous snapshot's count (default 50%), MUST be rejected: the previous snapshot stays
current, no snapshot is promoted, and the log states both counts and the threshold. The share
SHALL be configurable.

#### Scenario: Catalog collapses below the threshold

- **GIVEN** the service serves a snapshot of `generated-large` with the default threshold
- **WHEN** a refresh sees a catalog holding 40% as many entities
- **THEN** `snapshot.id` is unchanged for unpinned requests
- **AND** a log record gives the previous count, the new count and the threshold

#### Scenario: Zero entities

- **GIVEN** the service serves a snapshot of `star`
- **WHEN** a refresh receives `200` responses with zero entities
- **THEN** the refresh is recorded as failed and `snapshot.id` is unchanged

#### Scenario: Shrink above the threshold accepted

- **GIVEN** the service serves a snapshot of `generated-large` with the default threshold
- **WHEN** a refresh sees a catalog holding 60% as many entities
- **THEN** the new snapshot becomes current

### Requirement: OpenAPI document matches the handlers

`GET /api/v1/openapi.json` SHALL return an OpenAPI document generated from the served handlers,
describing every `/api/v1` route with its parameters, limits, response envelope and problem
responses, and no route that is not served. It SHALL equal the committed copy from which the
plugin's types are generated; a difference MUST fail the verification suite. Every operation in
it uses the GET method.

#### Scenario: Served document equals the committed copy

- **WHEN** the verification suite compares the document served by the service with the committed copy
- **THEN** they are identical, and the suite fails if a handler, parameter or response type changed without the copy being regenerated

#### Scenario: Document lists the served routes only

- **WHEN** a client reads `GET /api/v1/openapi.json`
- **THEN** its paths are exactly the `/api/v1` routes of the endpoint set, each with a `get` operation and no other method
- **AND** `limit` is documented with default 50 and maximum 500, and `depth` with maximum 3

### Requirement: Structured logs without secrets

The service SHALL write one JSON object per log record. Request records SHALL carry method,
route, status, duration and snapshot id; refresh records SHALL carry outcome, duration, entity
count and snapshot id. Logs MUST NOT contain the catalog token, the API token, an
`Authorization` header value, a catalog response body or an entity payload.

#### Scenario: Tokens never logged

- **GIVEN** the service runs with a catalog token and an API token, at the most verbose log level
- **WHEN** it performs a refresh, serves an authenticated request, refuses a request with a wrong token and handles a catalog `401`
- **THEN** neither configured token nor the wrong presented value appears anywhere in the log output

#### Scenario: Request record

- **GIVEN** the service serves a snapshot of `diamond`
- **WHEN** a client requests `GET /api/v1/targets`
- **THEN** one log record parses as JSON and carries the method, the route, status `200`, a duration and the snapshot id

#### Scenario: Catalog error body not logged

- **GIVEN** the catalog answers a refresh with `500` and a body containing a marker string
- **WHEN** the refresh fails
- **THEN** the log records the status and the failure, and the marker string appears nowhere in the log output
