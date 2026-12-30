# topology-visualization Specification

## Purpose

The Backstage frontend plugin that shows TARGET's results in two views, a ranked Targets view
with dossiers and what-if, and a Topology Explorer that draws bounded neighborhoods, calling the
read-only API through the Backstage proxy.

## Requirements

### Requirement: Navigation entry and two views

The plugin SHALL install into a Backstage application of the pinned release as a frontend plugin
and add one navigation entry titled TARGET. That entry SHALL open the Targets view; the Topology
Explorer SHALL be reachable from it and by its own URL. The plugin SHALL provide these two views
and no other page.

#### Scenario: Entry opens the Targets view

- **GIVEN** the Backstage test application with the plugin installed and a signed-in user
- **WHEN** the user selects the TARGET entry in the navigation
- **THEN** the Targets view is shown

#### Scenario: Explorer has its own address

- **GIVEN** a signed-in user
- **WHEN** the user opens the Topology Explorer URL with a target ref as a parameter
- **THEN** the Topology Explorer is shown centred on that target

### Requirement: Calls through the Backstage proxy

The plugin SHALL reach the API only through the Backstage proxy, resolving the proxy base URL
with Backstage's discovery API and sending requests with Backstage's fetch API so that the
user's Backstage credentials are attached. It SHALL send GET requests only, SHALL never hold or
send the TARGET API token, and SHALL never call the service's address directly.

#### Scenario: Requests go through the proxy

- **GIVEN** the Backstage test application with the proxy endpoint configured for GET only
- **WHEN** a signed-in user opens the Targets view and then the Topology Explorer
- **THEN** every request made by the plugin targets the proxy base URL returned by discovery, uses the GET method and succeeds
- **AND** no request from the browser goes to the service's own address

#### Scenario: Proxy base URL is not assumed

- **GIVEN** a Backstage application whose backend base URL differs from the default
- **WHEN** the plugin loads targets
- **THEN** the request uses the base URL returned by the discovery API

### Requirement: Targets table

The Targets view SHALL list targets in a table with, per row, the entity name, kind, system,
owner, labels, and the ranking dimensions returned by the API, each with its value. It SHALL NOT
show or compute a composite score. Selecting a column header SHALL request that sort order from
the API; the plugin SHALL NOT re-rank rows itself. More rows are loaded with the API's cursor.

#### Scenario: Table on the shared database fixture

- **GIVEN** the API serves a snapshot of `shared-database`
- **WHEN** the user opens the Targets view
- **THEN** the shared database appears as a row with its kind, owner, labels and blast radius value
- **AND** no column holds a combined score

#### Scenario: Sorting is delegated to the API

- **GIVEN** the Targets view shows a snapshot of `star`
- **WHEN** the user selects the fan-in column header
- **THEN** the plugin requests the targets sorted by fan-in and shows the rows in the order returned, the hub first

#### Scenario: Loading further rows

- **GIVEN** the API serves a snapshot of `generated-large`
- **WHEN** the user asks for more rows
- **THEN** the next page is requested with the cursor of the previous response and its rows are appended

### Requirement: Targets facets

The Targets view SHALL offer facets for kind, system, domain, owner and label. Choosing facet
values SHALL request the filtered list from the API and show the active facets; clearing them
restores the unfiltered list. Facets SHALL NOT change the values or ranks shown for a target.

#### Scenario: Facet by kind

- **GIVEN** the Targets view shows a snapshot of `shared-database`
- **WHEN** the user selects the kind facet value Resource
- **THEN** only Resource targets are listed, the active facet is visible, and the shared database shows the same values as before

#### Scenario: Facet with no result

- **WHEN** the selected facets match no target
- **THEN** the table shows an empty state naming the active facets, not an error

### Requirement: Dossier panel

Selecting a target in the Targets view SHALL open a panel showing that target's dossier as
returned by the API: labels with their evidence, blast radius with breakdowns, API operations,
consumers, shared resources, investigation questions, unknowns and confidence. The panel SHALL
offer the Markdown form of the dossier and links to the Topology Explorer centred on the target.
Dossier content is owned by target-dossier.

#### Scenario: Dossier of an API with operations

- **GIVEN** the Targets view shows a snapshot of `api-definitions`
- **WHEN** the user selects an API whose definition was parsed
- **THEN** the panel lists that API's operations and its consumers, and shows unknowns and confidence

#### Scenario: From dossier to explorer

- **GIVEN** an open dossier panel
- **WHEN** the user follows the explorer link
- **THEN** the Topology Explorer opens centred on the same target and on the same snapshot

### Requirement: What-if from the selected target

From a selected target the user SHALL be able to request a what-if removal of that target,
optionally with further entities or edges up to the API limit. The view SHALL show the result
returned by the API as a before and after comparison: entities that lose a required dependency,
impact by system, domain and owner, and the change in connected components. It SHALL state
that nothing was modified. The computation is owned by graph-analytics.

#### Scenario: What-if on the bridge fixture

- **GIVEN** the Targets view shows a snapshot of `bridge`
- **WHEN** the user runs a what-if removal of a node at one end of the bridge
- **THEN** the view shows the entities that lose a required dependency and a higher number of connected components after than before
- **AND** the Targets table and the snapshot id shown are unchanged

#### Scenario: Removal limit

- **WHEN** the user tries to add a fifty-first removal
- **THEN** the view refuses it and states the limit of 50, without sending a request

### Requirement: Explorer entry by search or target

The Topology Explorer SHALL start from a target passed to it or from an entity chosen through
its search field, which queries the targets endpoint by name, and SHALL draw only the neighborhood returned by the API for that entity. It
SHALL never request or draw the whole catalog. Before an entity is chosen it SHALL show the
search field and the overview aggregated by system and domain, not individual entities.

#### Scenario: Start from search

- **GIVEN** the explorer is open with no entity chosen on a snapshot of `generated-large`
- **WHEN** the user searches for an entity by name and selects it
- **THEN** the neighborhood of that entity is requested and drawn, with at most 500 elements on the canvas

#### Scenario: No entity chosen

- **GIVEN** the API serves a snapshot of `disconnected`
- **WHEN** the explorer is opened without a target
- **THEN** the aggregated overview and the search field are shown and no individual entity is drawn

### Requirement: Neighborhood expansion with truncation shown

Selecting a drawn node SHALL show its details and allow expanding its neighborhood, adding the
returned elements to the canvas without removing those already shown. When a response is
truncated, the explorer SHALL say so visibly and show on each affected node the number of hidden
neighbors. The canvas SHALL never be presented as complete when a truncation marker was received.

#### Scenario: Expanding a leaf of the star

- **GIVEN** the explorer is centred on a leaf of `star` at depth 1
- **WHEN** the user expands the hub
- **THEN** the other leaves are added to the canvas and the original leaf and hub remain

#### Scenario: Truncated hub

- **GIVEN** the explorer is centred on the target with the highest fan-in of `generated-large`
- **WHEN** the API answers with `truncated: true`
- **THEN** a visible notice says the neighborhood is partial
- **AND** each node with hidden neighbors shows their count

#### Scenario: Node details

- **WHEN** the user selects a drawn node
- **THEN** its name, kind, type, owner, system and labels are shown, with a link to its dossier

### Requirement: Relation class filters and direction display

The explorer SHALL let the user choose which dependency relation classes are requested and drawn
(technical, infrastructure, API consumption, API provision) and the direction of expansion
(dependents, dependencies, both). Every edge SHALL be drawn with an arrow from the entity that
requires to the entity that is required, and the canvas SHALL carry a legend saying so.
Ownership and containment SHALL never be drawn as edges.

#### Scenario: Direction on the linear chain

- **GIVEN** the explorer is centred on the middle node of `linear-chain`
- **WHEN** the user chooses the direction dependents
- **THEN** only the nodes that can reach the middle node are drawn, each arrow pointing toward what is required

#### Scenario: Class filter

- **GIVEN** the explorer shows a neighborhood of `shared-database`
- **WHEN** the user deselects the infrastructure class
- **THEN** the neighborhood is requested without that class and no infrastructure edge is drawn

#### Scenario: Ownership is not an edge

- **GIVEN** any fixture, each of which contains an `ownedBy` relation
- **WHEN** the explorer draws a neighborhood of it
- **THEN** no edge on the canvas represents ownership or containment, and owners appear only as node attributes

### Requirement: Path highlighting

The explorer SHALL let the user pick two entities and SHALL highlight the shortest declared
dependency path between them as returned by the API, adding its elements to the canvas when
absent. When the API reports no path, the explorer SHALL say that no declared dependency path
exists from the first to the second, and MUST NOT describe any path as an alternative or
fallback.

#### Scenario: Path along the chain

- **GIVEN** the explorer shows a snapshot of `linear-chain`
- **WHEN** the user asks for the path from the first node of the chain to the last node it requires
- **THEN** every node and edge of the chain is highlighted and the rest of the canvas is visually subdued

#### Scenario: No path between islands

- **GIVEN** the explorer shows a snapshot of `disconnected`
- **WHEN** the user asks for a path between entities of two different islands
- **THEN** a message says no declared dependency path exists and nothing is highlighted

#### Scenario: One path shown among several

- **GIVEN** the explorer shows a snapshot of `multi-path`
- **WHEN** the user asks for a path between the two ends
- **THEN** exactly the path returned by the API is highlighted and no text calls another route redundant, alternative or fallback

### Requirement: Compound nodes with grouping toggle

The explorer SHALL draw systems and domains as enclosing compound nodes around their member
entities, and SHALL offer a toggle that switches grouping off and on without a new request.
Grouping is presentation only: it SHALL NOT add, remove or redirect any edge, and a compound
node SHALL never be an edge endpoint.

#### Scenario: Grouped by system

- **GIVEN** the API serves a snapshot of `shared-database`
- **WHEN** the explorer draws a neighborhood spanning two systems
- **THEN** the entities of each system are drawn inside a box labelled with the system name

#### Scenario: Toggle off

- **GIVEN** a grouped neighborhood
- **WHEN** the user switches grouping off
- **THEN** the same entity nodes and the same edges are drawn without enclosing boxes, and no request is sent

### Requirement: API text never rendered as HTML

Every string that comes from the API (names, titles, descriptions, tags, owners, operation
paths, findings, problem details, Markdown dossiers) SHALL be rendered as text, in the tables,
panels, tooltips and on the canvas. The plugin MUST NOT interpret such a string as HTML or
script, and MUST NOT build a link from it other than to a Backstage entity page or an `http` or
`https` address.

#### Scenario: Markup in an entity title

- **GIVEN** an API response in which an entity title is `<img src=x onerror=alert(1)>`
- **WHEN** the Targets table, the dossier panel and the explorer show that entity
- **THEN** the literal characters are displayed, no image element is created and no script runs

#### Scenario: Script link in a Markdown dossier

- **GIVEN** a dossier whose text contains a link with a `javascript:` address
- **WHEN** the panel shows the dossier
- **THEN** no element with that address is clickable

### Requirement: Wording rules visible in the interface

Wherever a blast radius is shown, the words "upper bound over declared dependencies" SHALL
appear with it. The interface SHALL write "Potential SPOF" and never "SPOF" alone, SHALL mark
catalog-derived facts as declared, and MUST NOT use "redundant", "alternative path" or
"fallback". Both views SHALL show the snapshot id, its ingestion time and the excluded types
with their counts. Connectivity results SHALL NOT be worded as propagation.

#### Scenario: Blast radius label

- **GIVEN** the Targets view shows a snapshot of `shared-database`
- **WHEN** the user opens the dossier of the shared database
- **THEN** its label reads "Potential SPOF" and the blast radius is captioned "upper bound over declared dependencies"

#### Scenario: Exclusions stated

- **GIVEN** the API serves a snapshot of `library-pass-through` with the default configuration
- **WHEN** the user opens either view
- **THEN** the view states that `library` components are excluded and how many, next to the snapshot id and ingestion time

#### Scenario: Forbidden words absent

- **WHEN** every static text of the plugin is searched
- **THEN** "redundant", "alternative path" and "fallback" do not occur, and "SPOF" occurs only preceded by "Potential"

### Requirement: Link to Catalog Graph

For a selected entity the plugin SHALL offer a link to the Backstage Catalog Graph page rooted
at that entity, for free-form relation browsing, and a link to its catalog entity page. The
plugin SHALL NOT provide a free-form query language over relations, nor draw an ownership or
containment graph, which Catalog Graph covers; its dependency-class filters and kind facet are
unaffected.

#### Scenario: Link from the dossier panel

- **GIVEN** an open dossier panel for a component of `diamond`
- **WHEN** the user follows the Catalog Graph link
- **THEN** the Catalog Graph page opens with that component as root entity

### Requirement: One snapshot per view

A view SHALL send the snapshot id of its first response with every later request it makes, so
that table, dossier, what-if and neighborhoods shown together come from one snapshot. When the
API answers that the snapshot or a cursor is no longer available, the view SHALL say that the
data was refreshed and offer to reload on the current snapshot; it MUST NOT mix rows or graph
elements of two snapshots.

#### Scenario: Refresh while a view is open

- **GIVEN** the Targets view was loaded on snapshot `A` and the service has since refreshed to `B`
- **WHEN** the user opens a dossier
- **THEN** the dossier is requested with snapshot `A` and the panel shows the same snapshot id as the table

#### Scenario: Snapshot no longer held

- **GIVEN** a view loaded on snapshot `A`, which the service no longer holds
- **WHEN** the user asks for more rows or expands a node and the API answers `410` or `404` for the snapshot
- **THEN** a notice says the data was refreshed and offers a reload, and the stale rows are not combined with new ones

### Requirement: Behaviour when the API is unavailable or unauthorized

When a request fails, the view SHALL keep its frame and show a text error state instead of
partial or stale data presented as current. For `401` it SHALL say the user must be signed in to
Backstage, or that the proxy credentials were refused, without showing a token. For an
unreachable service, a `5xx` or a `503` not-ready answer it SHALL say that TARGET is unavailable
and offer a retry. It SHALL show the problem title and detail as text, never a stack trace.

#### Scenario: Service down

- **GIVEN** the proxy cannot reach the service
- **WHEN** the user opens the Targets view
- **THEN** a message says TARGET is unavailable and a retry control is shown, and no empty table is presented as a result

#### Scenario: Unauthorized

- **GIVEN** the proxy or the service answers `401`
- **WHEN** the user opens the Topology Explorer
- **THEN** a message says access was refused and to sign in or contact the operator, and the response body's stack trace, if any, is not displayed

#### Scenario: Retry succeeds

- **GIVEN** an error state after the service was unavailable
- **WHEN** the service is back and the user selects retry
- **THEN** the view loads normally
