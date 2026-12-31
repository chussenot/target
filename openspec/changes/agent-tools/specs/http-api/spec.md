## MODIFIED Requirements

### Requirement: Neighborhood cap and truncation marker

`GET /api/v1/graph/neighborhood` SHALL accept `ref`, `depth` (1 to 3), `direction`, `classes` and
`limit` (1 to 500, default 500), and return at most `limit` nodes plus edges. When the cap or the
depth leaves neighbors out, the response SHALL carry `truncated: true` and, for each returned node
with omitted neighbors, a `hiddenNeighbors` count. Otherwise `truncated` is `false`. A `depth` or
`limit` outside its range MUST return `400`. The selection of what is returned SHALL be
deterministic.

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

#### Scenario: Limit given by the client

- **GIVEN** the service serves a snapshot of `star`, whose hub has 5 dependents
- **WHEN** a client requests the neighborhood of the hub with `depth=1` and `limit=7`
- **THEN** the hub, 3 dependents and the 3 edges between them are returned, no edge without both its ends, and `truncated` is `true`
- **AND** the hub reports 2 hidden neighbors

#### Scenario: Limit outside its range

- **WHEN** a client requests a neighborhood with `limit=0`, then with `limit=501`
- **THEN** each response status is `400` with a problem document naming `limit`

#### Scenario: Request without a limit

- **WHEN** a client requests a neighborhood without `limit`, then the same with `limit=500`
- **THEN** the two bodies are byte-identical
