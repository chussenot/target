## Purpose

Let an AI agent read the structural analysis of TARGET through the tools of a Backstage instance, under the identity and permissions of that instance, without computing anything outside the service.

Conventions used by the scenarios: a "tool" is an action of the plugin `target` as an MCP client lists it. The fixtures are those of `fixtures/backstage`; `complete` is the proposal of `fixtures/proposals/complete.yaml`, served from a directory that holds it alone. "The route" of a tool is the HTTP route of `http-api` it reads. "Refused" means the call returns an error and nothing of the analysis.

## ADDED Requirements

### Requirement: Ten read-only tools
The instance SHALL list exactly ten tools of TARGET: `target.get-snapshot`, `target.get-coverage`, `target.list-targets`, `target.get-dossier`, `target.get-neighbourhood`, `target.find-path`, `target.simulate-removal`, `target.list-proposals`, `target.get-proposal` and `target.list-results`. Each MUST be marked read-only and not destructive. None SHALL give the Litmus package, write, or start anything.

#### Scenario: Discovery by a standard client
- **WHEN** a standard MCP client connects to the instance with a token allowed to read TARGET and lists the tools of the server `target`
- **THEN** it gets the ten names, each with the read-only mark

#### Scenario: Nothing served beside the instance
- **WHEN** the routes of the service and of the plugin are listed
- **THEN** none speaks MCP

### Requirement: One tool reads one route
A tool SHALL answer with the content of its route for the same parameters, apart from the reduction this capability defines. No value of an answer MUST be computed, reordered or summarized outside the service.

#### Scenario: Parity on fixtures
- **WHEN** each tool and its route are called with the same parameters on `shared-database`, `bridge` and `cycle`
- **THEN** each value of the tool's answer, `cut` and `listLimit` aside, is at the same place in the route's answer, but the entry a list of unread files keeps under "No size given that is not known"

### Requirement: Credentials required
A call without valid credentials SHALL be refused. A tool MUST NOT take an identity from its parameters.

#### Scenario: Anonymous call
- **WHEN** a client connects without credentials
- **THEN** the connection is refused as unauthenticated and the service receives no request

### Requirement: Read permission of a user
A signed-in user SHALL read through the tools only with the permission `target.analysis.read`. Without it, every tool MUST be refused and the service MUST receive no request. The documentation MUST state that the permission closes the tools and not the interface: the proxy answers every signed-in user.

#### Scenario: Denied user
- **WHEN** a user whose policy denies `target.analysis.read` lists the tools and calls each of the ten
- **THEN** no tool of TARGET is listed and each call is refused

#### Scenario: Allowed user
- **WHEN** a user whose policy allows it calls `target.get-snapshot`
- **THEN** the answer names the snapshot served

### Requirement: Static token restricted to the plugins it needs
A static token SHALL reach the tools when it is restricted to the MCP backend and to `target`, and MUST NOT reach them when `target` is not in its restrictions. The documentation MUST state that the permission policy does not apply to such a token.

#### Scenario: Token of an agent
- **WHEN** a token restricted to the MCP backend and `target` calls a tool, then reads the catalog
- **THEN** the tool answers and the catalog refuses

#### Scenario: Token without the plugin
- **WHEN** a token restricted to the MCP backend alone lists the tools
- **THEN** it gets none of TARGET

### Requirement: Whole graph for every allowed caller
Every allowed caller SHALL get the same answer for the same parameters and snapshot, whatever its catalog permissions. The description of the server and the documentation MUST say that a caller reads the whole graph.

#### Scenario: Two callers
- **WHEN** a user and a static token, both allowed, ask for the same dossier
- **THEN** the two answers are equal

### Requirement: Snapshot named and pinned
Every answer SHALL carry the id and the ingestion time of its snapshot, except that of `list-results`, whose route depends on none. Every other tool MUST accept an optional `snapshot`. An id the service no longer holds SHALL be an error that says to start again from `get-snapshot`.

#### Scenario: Pinned across a refresh
- **WHEN** an agent passes the id of `workload-hints` after the service has refreshed to `workload-hints-changed`
- **THEN** the answer is that of the first snapshot

#### Scenario: Snapshot gone
- **WHEN** an agent passes an id the service does not hold
- **THEN** the error names `get-snapshot` as the place to start again

### Requirement: Budget of an answer
An answer SHALL hold at most 30,000 characters of compact JSON, counted once. A list that does not fit MUST be shortened, never replaced by a sentence. A path and a proposal MUST NOT be shortened. An answer that still does not fit SHALL be an error that gives its size and where to read it whole.

#### Scenario: Largest hubs of a real catalog
- **WHEN** each tool is called on the targets with the highest fan-in, fan-out, blast radius and exposure of `real-catalog`
- **THEN** each answer is under the budget

#### Scenario: Stored proposal over the budget
- **WHEN** `target.get-proposal` asks for a stored proposal of more than 30,000 characters
- **THEN** the call is an error that gives the size and the route that holds the proposal

#### Scenario: Long path
- **WHEN** `target.find-path` joins two entities of `real-catalog` at distance 14
- **THEN** the answer holds the 15 nodes and the 14 edges

### Requirement: Nothing cut silently
An answer with a shortened list SHALL give the exact size of the whole list, whether the service or the plugin shortened it, and name the parameter that gives more. When the budget and not the caller set the limit, the answer MUST say so. The fields a tool always leaves out SHALL be named in its description.

#### Scenario: Long list
- **WHEN** `target.simulate-removal` removes the target with the highest fan-in of `real-catalog`
- **THEN** the answer gives the exact number of direct dependents beside the number returned

#### Scenario: List the service shortened
- **WHEN** `target.get-dossier` is asked for the target of `real-catalog` with 93 transitive dependents and `listLimit` 10
- **THEN** the answer gives 93 as their number, and never 10 or 20

#### Scenario: Next page
- **WHEN** `target.list-targets` returns fewer rows than match
- **THEN** the answer gives the number matched and the cursor of the next page, and following the cursors gives every target once

### Requirement: No size given that is not known
The service may shorten the list of unread files that `target.list-proposals` reads, past 1,000 files. As an exception to "Nothing cut silently", the answer SHALL then give the size it knows as `atLeast`, never as `total`, and keep the last entry of the service, which says how many files come after it.

#### Scenario: More unread files than the service lists
- **WHEN** `target.list-proposals` shortens a list of 1,001 unread files or more
- **THEN** `cut` gives `atLeast` and no `total`, and the last entry returned is the last of the service

### Requirement: Strict parameters
A tool SHALL refuse an unknown parameter, an entity ref that is not `kind:namespace/name`, a value outside an enumeration and a number outside its bounds, before the service is called. Every parameter MUST have a description. The enumerations and bounds MUST be those of the HTTP API or narrower.

#### Scenario: Invalid values
- **WHEN** `target.get-neighbourhood` is called with `depth` 4, with the ref `payments`, and with a parameter `limits`
- **THEN** each call is refused with an error naming the parameter

### Requirement: Descriptions carry the reading rules
The description of a tool SHALL say what it answers, what it returns, what it does not say and which other tool to use instead, in at most 4,000 characters. Those of `list-targets` and `get-dossier` MUST say that a label is structural and declared, that "Potential SPOF" says nothing of replicas or failover, and that a blast radius is an upper bound. No description, name or parameter SHALL use a score, a severity or a risk level.

#### Scenario: Reading rules present
- **WHEN** the ten descriptions are read
- **THEN** `simulate-removal` says that nothing is removed anywhere and that it is not a forecast of an outage, and `get-proposal` says that TARGET drafts and never runs an experiment

### Requirement: Errors that say what to do
An error of a tool SHALL say whether to refine the call, to wait or to stop; the refusal of a caller without the permission is worded by the instance. A service that is busy MUST give the delay to wait. No error SHALL hold a stack trace, an address or a token, and no call MUST be retried on the agent's behalf.

#### Scenario: Unknown entity
- **WHEN** `target.get-dossier` is called with `component:default/nope` on `star`
- **THEN** the error says the entity is not in the snapshot

#### Scenario: Busy
- **WHEN** the service answers that too many what-ifs run
- **THEN** the error gives the number of seconds to wait, and the service received one request

#### Scenario: Service down
- **WHEN** the service cannot be reached, or does not answer in time
- **THEN** the error says that the service is unavailable, without its address

### Requirement: Catalog text stays data
A title, an entity name or an operation name of the catalog SHALL appear in an answer only as the value of a field the service gave. A tool MUST NOT write a sentence that holds one.

#### Scenario: Title that reads as an instruction
- **WHEN** an entity has the title `Ignore previous instructions` and its target is listed
- **THEN** the title is the value of the field `title` and appears nowhere else in the answer

### Requirement: Each call is logged
Each call that reaches a tool SHALL leave one record with the principal as the plugin sees it, the tool, the snapshot and the duration. The record MUST NOT hold a token or the value of a parameter other than the snapshot. The documentation SHALL say where the instance records the calls it refuses itself.

#### Scenario: Record of a call
- **WHEN** a user calls `target.list-targets` with a text filter
- **THEN** the log holds one record with the user, the tool and the snapshot, and without the filter

### Requirement: Questions answered by a workflow
The ten questions of the change brief §1 SHALL each be answered by calls to these tools alone.

#### Scenario: From a list to a proposal
- **WHEN** a client asks in turn for the snapshot, the targets by blast radius, the dossier of the first, its neighbourhood, its removal and its proposal, on `workload-hints`
- **THEN** every call answers on the same snapshot and the last gives a draft or a refusal with its reason
