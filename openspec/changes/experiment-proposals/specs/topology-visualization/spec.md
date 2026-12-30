## ADDED Requirements

### Requirement: Experiments section in the dossier panel

The dossier panel of the Targets view SHALL hold an Experiments section for the selected
target, below the dossier content, which stays as it is. The section SHALL be loaded on the
snapshot of the view. The plugin SHALL keep its two views and add no page, no navigation entry
and no list of every stored proposal.

#### Scenario: Section for a labelled hub

- **GIVEN** the Targets view shows a snapshot of `workload-hints`, the service reading the proposals directory `stored`
- **WHEN** the user selects `hub-selector`
- **THEN** the panel shows the dossier as before and, below it, an Experiments section with a draft, the stored proposals of `hub-selector` and their results

#### Scenario: Still two views

- **WHEN** the routes and the navigation entries of the plugin are listed
- **THEN** they are the Targets view and the Topology Explorer, and no other

#### Scenario: Same snapshot as the table

- **GIVEN** the Targets view was loaded on snapshot `A` and the service has since refreshed to `B`
- **WHEN** the user opens the Experiments section of a target
- **THEN** the draft and the stored proposals are requested with snapshot `A`

### Requirement: Draft shown with the source of each fact

The section SHALL show the draft the API gives for the selected target and label: its
hypothesis, its fault, and each fact of the workload and of the probes marked with its source,
`declared`, `supplied`, `inferred` or `missing`, with the rule and the evidence. A suggestion
SHALL be drawn as a suggestion, never as a value. What blocks an export SHALL be listed, and
the age of the workload hints stated as the first ingest time of the snapshot.

#### Scenario: Draft with declared hints

- **GIVEN** the Experiments section of `hub-selector` on `workload-hints`
- **WHEN** the draft is shown
- **THEN** the selector and the namespace are marked `declared` with their annotation keys, the environment, the workload kind, the service account and the probe URL are marked `missing` and listed as what blocks an export, and the first ingest time of the snapshot is shown beside the hints

#### Scenario: Inferred selector

- **GIVEN** the Experiments section of `hub-name`
- **WHEN** the draft is shown
- **THEN** the selector field is empty, and `backstage.io/kubernetes-id=hub-name` is shown apart as a suggestion with its reasoning and the statement that it blocks an export

#### Scenario: Label chosen

- **GIVEN** `hub-selector`, which carries two labels that give a draft
- **WHEN** the section opens
- **THEN** it says the draft is for "Potential SPOF" and lets the user ask for the draft of "Fan-in hub"

### Requirement: Refusal shown with its reason

When the API answers a draft or a package with a refusal, the section SHALL show the reason in
words and its reason id as an expected answer, not as an error state, and SHALL show no draft,
no preview and no download for it.

#### Scenario: Multi-provider API

- **GIVEN** the Targets view shows a snapshot of `proposal-rows`
- **WHEN** the user selects `pay-api`
- **THEN** the section says no experiment is proposed, with the reason `multi-provider-api` and the two providers, and no error banner is shown

#### Scenario: Resource without hints

- **WHEN** the user selects `ledger` on `proposal-rows`
- **THEN** the section shows the reason `resource-without-hints` and no draft

### Requirement: YAML to copy and no editing

The section SHALL offer the YAML of a draft and of a stored proposal as text to copy, and a
link to the how-to that explains how to complete a draft and store it. Completing a draft is a
change to a file made outside the plugin: the section SHALL hold no form field, editor or
control that changes a proposal.

#### Scenario: Copy the draft

- **GIVEN** the draft of `hub-selector`
- **WHEN** the user asks for the YAML
- **THEN** the text shown is the body the API gives with `format=yaml`, and a link to the how-to is shown beside it
- **AND** the snapshot shown beside it is read from the proposal and from the JSON answers, never from a response header: the Backstage proxy forwards none of the service's own

#### Scenario: Nothing to fill in

- **WHEN** the Experiments section of any target is rendered
- **THEN** it holds no text input, no select and no editor bound to a field of a proposal

### Requirement: Stored proposals with their three facts

For the selected target the section SHALL list its stored proposals, each with its id, the
start of its digest, and its three facts side by side as the API gives them: completeness with
its reasons, origin with its differences, results. The facts SHALL NOT be merged into one badge
or word. Where the origin is shown, the section SHALL say that workload hints are not compared.
When no proposals directory is configured, the section SHALL say so.

#### Scenario: Complete proposal with results

- **GIVEN** the Experiments section of `hub-selector`, the service reading `stored`
- **WHEN** the stored proposals are shown
- **THEN** `complete` is listed as complete, with its origin and its two results, each fact under its own heading

#### Scenario: Origin changed

- **GIVEN** a stored proposal whose origin the API reports as `changed` with one difference
- **WHEN** it is shown
- **THEN** the section reads "origin: changed", shows the difference, and does not use the word "drift"

#### Scenario: No directory

- **GIVEN** the service started without a proposals directory
- **WHEN** the section opens
- **THEN** it shows the draft and says that no proposals directory is configured

### Requirement: Package preview and download

For a complete stored proposal the section SHALL show the files of its package as text, from
the one document the API returns, and offer each file for download, fetched through the
Backstage fetch API and saved from the browser under the name the document gives. Beside the
preview it SHALL show that the engine is stopped and the sentence that Litmus 3.33.0 has no
opt-in of the workload, in the words of the package README.

#### Scenario: Preview of the complete proposal

- **GIVEN** the Experiments section of `hub-selector`, the service reading `stored` with `kind-test` allowed
- **WHEN** the user opens the package of `complete`
- **THEN** the four files are shown as text, `manifests/chaosengine.yaml` with `engineState: stop`, and the sentence about the absent opt-in is shown beside them

#### Scenario: Download of a file

- **WHEN** the user downloads `manifests/chaosengine.yaml`
- **THEN** the saved file has the bytes of the `text` the API gave, the request went through the proxy by GET, and no link in the page points at the service or the proxy with a token

#### Scenario: Package refused

- **GIVEN** the service started with no allowed environment
- **WHEN** the user opens the package of `complete`
- **THEN** the section shows the refusal `environment-not-allowed` and no file

### Requirement: Results beside the labels

The section SHALL show each result of a stored proposal in a block of its own: the reading, the
verdict as Litmus gave it, each probe with its role, the time or "not known", and whether it
was made for this version of the proposal or for another. A result SHALL never change how a
label, its evidence, the rank or the blast radius of the target are drawn, in the panel or in
the table.

#### Scenario: Supporting result

- **GIVEN** `hub-selector`, whose stored proposal `complete` has a result that reads `supports`
- **WHEN** the panel is shown
- **THEN** the result block says the result supports the hypothesis, and the label of `hub-selector` still reads "Potential SPOF" with the same evidence, in the panel and in the table

#### Scenario: Result of another version

- **GIVEN** a result the API marks as made for another version
- **WHEN** it is shown
- **THEN** the block says so and shows the start of the digest it was made for

#### Scenario: Table untouched

- **WHEN** the Targets table is rendered with and without stored results for its targets
- **THEN** its rows, labels, ranks and order are the same

### Requirement: Label, proposal, package and result drawn as four things

The panel SHALL draw the label of the dossier, the proposal, the package and the result as four
visually distinct blocks, each with its own heading that names what it is. Declared structure
and observed outcome SHALL NOT share a block, a badge or a sentence.

#### Scenario: Four headings

- **GIVEN** the panel of `hub-selector` with a complete stored proposal and a result
- **WHEN** it is rendered
- **THEN** the labels, the proposal, the package and the result each stand under a heading of their own, and no element holds both a label and a reading

### Requirement: No control that writes or executes

The plugin SHALL offer no control that applies, starts, schedules, stops or approves an
experiment, that saves, completes or deletes a proposal, or that attaches a result. Every
request the Experiments section makes SHALL be a GET through the Backstage proxy.

#### Scenario: Controls of the section

- **WHEN** every button, link and menu item of the Experiments section is listed, in every state
- **THEN** each one copies text, downloads a file, opens a link, selects a label or expands a block, and none is named or behaves as apply, run, start, stop, schedule, approve, save or attach

#### Scenario: The service saw GET only

- **GIVEN** the Backstage test application, the proxy and the service reading `stored`
- **WHEN** a signed-in user opens the Experiments section, reads a draft, copies its YAML, previews a package, downloads its files and reads the results
- **THEN** the log of the service holds GET requests only, and every file of `stored` has the bytes it had before

### Requirement: Experiment wording in the interface

The section SHALL say that a result `supports` or `contradicts` a hypothesis or is
`inconclusive`, observed once in one environment, and MUST NOT use "proves", "proof",
"confirms" or "disproves", nor call a proposal approved, exported or executed. It SHALL keep
"Potential SPOF" whatever the reading, and state that TARGET records no approval and executes
nothing.

#### Scenario: Static text

- **WHEN** every static text of the Experiments section is searched
- **THEN** "proves", "proof", "confirms", "disproves", "approved", "redundant", "alternative path" and "fallback" do not occur, and "SPOF" occurs only preceded by "Potential"

#### Scenario: What TARGET does not do

- **WHEN** the section is shown for any target
- **THEN** it states that TARGET executes nothing and records no approval, and that a package is applied and started by a person, elsewhere

### Requirement: Proposal text never rendered as HTML

Every string of a proposal, a refusal, a package file or a result SHALL be rendered as text,
as the existing rule for API text requires: a title, a description, a URL of a probe, a README
or an error output of Litmus MUST NOT be interpreted as HTML, Markdown or script, and a probe
URL SHALL NOT be made a clickable link.

#### Scenario: Markup in a stored proposal

- **GIVEN** a stored proposal whose title is `<img src=x onerror=alert(1)>` and whose README text holds a Markdown link with a `javascript:` address
- **WHEN** the section shows the proposal and the package preview
- **THEN** the literal characters are displayed, no image element is created, no script runs, and nothing with that address is clickable
