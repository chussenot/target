---
title: Status
description: Where the work stands. Updated at the end of every session.
audience: everyone
status: active
updated: 2027-01-01
---

# Status

**Stage:** Phase 4 of the change brief, implementation, is under way, in the order of the plan.
Gate 3 of the change [experiment proposals](../explanation/brief-experiment-proposals.md) was
approved on 2026-12-30 by one instruction of the operator: make a recommendation for every
decision and follow them. The sixteen recommendations of
[reviews/gate-3.md](../explanation/reviews/gate-3.md) are followed as its "Outcome" says; the
operator did not answer them one by one and can reopen any of them. Of the change,
the contract of a proposal, its generation, its export, the results and the status of a stored proposal
are built, with five commands, `target proposal draft`, `validate`, `export` and `status` and
`target result attach`, and four routes, `/api/v1/proposal`, `proposals`, `proposal/package` and
`results`: the dossier panel of the plugin shows the draft, the stored proposals, their packages and their results. The manifests
take a proposals directory, optional and mounted read-only. The Litmus package:
exported, run once on kind; not yet run by the operator. See "Experiment proposals, Phases 0 to 3" below.

**A research task is at its gate.** The [graph research brief](../explanation/brief-graph-research.md) asked what would make TARGET better at finding structural
risk, choosing an experiment and reading its result. Eight [studies](../explanation/studies/index.md) answer, and [gate 5](../explanation/reviews/gate-5.md) waits for the operator, but for its decision 3: the three
documentation items are written. Nothing of the product changed.

**A second research task is at its gate.** The [impact research brief](../explanation/brief-impact-research.md) asked what TARGET can say of the products exposed when something
becomes unavailable. Three linked [studies](../explanation/studies/what-a-dependency-means.md) answer, and [gate 6](../explanation/reviews/gate-6.md) waits for the operator. It recommends one option, one count
and the upper level of domains. Nothing of the product changed.

**A study on prediction is done**, asked by the operator on 2027-01-01: [where it can break](../explanation/studies/where-it-can-break.md). Its first recommendation needs no code: choose experiments by betweenness,
not by blast radius. Its predictions were compared with no outage; past incidents, from the operator, would do it.

**A second change is open, [tools for agents](../explanation/brief-mcp.md)** (`agent-tools`), started on
2026-12-31 by decision of the operator while task 6.6 waits. Its Phases 1 to 3 are done on paper: one study, ADRs 0029
to 0033, risks R64 to R71, two delta specs, a plan of 15 tasks and their beads `tgt-mcp-*`.
[Gate 4](../explanation/reviews/gate-4.md) approved it on 2026-12-31, by the operator's instruction that the author decide on
its recommendations. The operator asked on 2026-12-31 that the build go to its end without stopping at
another gate. Built: Slice 1, the backend plugin with its first tool, `target.get-snapshot`, served by the test application and
called by a standard MCP client (`mise run mcp-test`); Slice 2, `get-coverage`, `list-targets`, `get-dossier`, `get-neighbourhood` and `find-path`, each answer
under 30,000 characters; Slice 3, `simulate-removal`, `list-proposals`, `get-proposal` and `list-results`; task 4.1, the ten
tools compared with the service through a standard client; and tasks 4.2 and 4.3, [the reference page](agent-tools.md) and
[the how-to](../how-to/connect-an-agent.md). Task 4.4, [the independent review](../explanation/reviews/agent-tools.md),
found no blocker, and its findings are resolved. The plan is done; the change is not archived. Never installed on another
instance. Not tested: the sign-in of an MCP client by a user, a Backstage other than 1.58.0, and a client other than the MCP
SDK and Claude Code 2.1.358.

**Still asked of the operator:** the count of workload hints on the real catalog
(`mise run hints-count`), which Slice 2 was built without (R39); and the experiment gate, task 6.6, at the end
of the plan. And, before the plugin of the tools for agents is installed on an instance, the reading of its
`backend.auth.externalAccess` ([Gate 4](../explanation/reviews/gate-4.md), decision 2).

**The MVP is finished:** Stage F, MVP verification. Slice 5: the demo (`tgt-5.1`), the performance baseline
(`tgt-5.2`), the image, the manifests and their smoke test (`tgt-5.3`) and the documentation
with the independent review against brief §15 (`tgt-5.4`) are closed, and so is the epic. Gates 1 and 2 are passed:
[reviews/gate-1.md](../explanation/reviews/gate-1.md) and [reviews/gate-2.md](../explanation/reviews/gate-2.md).
Work queue: `bd ready`.

**The independent review ([reviews/mvp.md](../explanation/reviews/mvp.md), 2026-12-30): no blocker.** Points
2 to 9 and 11 of brief §15 met, points 1 and 10 partly met; one major and seven minor
findings. Seven are resolved, one is recorded and not fixed: under the default thresholds a
third of the generated catalog is a "Potential SPOF" (R9). **The resolutions were not
re-reviewed by the independent reviewer.**

**The data gate (`tgt-1.12`) was taken on 2026-12-30: continue.** One real catalog of 10,807
entities was ingested and its coverage and label counts read:
[Data gate](../explanation/reviews/data-gate.md). No label was compared with an incident, and
the service and the plugin were not run against that catalog ([risks.md](../explanation/risks.md)).

| Stage | State |
|---|---|
| 0 Bootstrap | done |
| A Research | done: seven spikes, their studies in [studies](../explanation/studies/index.md) |
| B Architecture | approved: [architecture.md](../explanation/architecture.md), 16 ADRs, [risks.md](../explanation/risks.md) |
| Gate 1 | approved 2026-12-29 |
| C OpenSpec, D Beads | done: 8 specs, the plan in `openspec/changes/archive/2026-12-30-target-mvp/tasks.md`, 49 beads today (45 at Gate 2) |
| Gate 2 | passed by instruction, review findings resolved |
| E Implementation | Slice 1 done, the data gate included: `ingest`, `coverage`. Slice 2 done: `targets`, `whatif`, `diff`, `dossier`, the generated catalogs and `mise run bench`. Slice 3 done: `target serve`, every endpoint of brief §9 and the OpenAPI document. Slice 4 done: the plugin, its two views, and `mise run e2e`. Used step by step in the [tutorials](../tutorials/index.md) |
| F MVP verification | Slice 5: 5.1 to 5.4 done: the review ran, its findings are resolved or recorded, the resolutions not re-reviewed |
| Change "experiment proposals", Phases 0 to 3 | done on paper: four studies, 12 ADRs (0017 to 0028), the architecture, risks R35 to R63, 6 delta specs, the plan in `openspec/changes/experiment-proposals/tasks.md`, 60 beads. No production code |
| Gate 3 | approved 2026-12-30, by the operator's instruction to follow the recommendations of the packet: [reviews/gate-3.md](../explanation/reviews/gate-3.md), "Outcome". ADRs 0017 to 0021, 0026 and 0028 approved; 0022 to 0025 and 0027 approved subject to task 3.3, since run. The independent review found no blocker; its findings are resolved or recorded, the resolutions not re-reviewed |
| Change "experiment proposals", Phase 4 | under way. Done: Slice 1, 1.1 to 1.11, the crates, the contract, its fixtures, its validation rules, its JSON Schema, `target proposal validate` and [its reference](experiment-proposals.md); 3.1 to 3.3, the vendored files, `mise run litmus` and [Litmus confirmations](../explanation/studies/litmus-confirmations.md), whose two questions are settled in the [Gate 3 packet](../explanation/reviews/gate-3.md); 3.4 to 3.6, the `ChaosEngine` of a complete proposal and the refusals of the export; 3.7 to 3.10, `target proposal export`, the package with its README, the golden packages, their offline check against the CRDs and `mise run litmus -- dry-run`. The engine of the fixture `complete` was accepted by the API server under strict validation, stayed inert until a person activated it, and ran to `Pass` on the harness cluster. On 2026-12-30 the cluster accepted both manifests of the three golden packages as a server-side dry run, and two packages with two probes each were applied and started by hand: `Pass` with every endpoint answering, and no pod deleted when a precondition failed. 2.1 to 2.7, the catalog fixtures of the proposals, the workload hints, the origin, the decision between a draft and a typed refusal, `target proposal draft` with twelve golden drafts, and [its reference](experiment-proposals.md#drafts). 3.11, the reference of the export and [Export a proposal and hand over the package](../how-to/export-a-proposal.md), whose path a test runs. 4.5, the comparison of an origin with the label recomputed on a snapshot, in `target-core`. 4.1 to 4.4, the result document, the reading of a run, `target result attach` and the reader of a proposals directory. 4.6 to 4.8, `target proposal status`, the tests that a proposals directory changes no report and no stored file, their [reference](experiment-proposals.md#the-three-facts) and [Attach the result of a run](../how-to/attach-a-result.md). 5.1 and 5.3, the schema of a proposal in the OpenAPI document and the route of a draft. 5.6, the draft in the Experiments section of the plugin. 5.2, 5.4 and 5.5, the routes of the stored proposals, of a package and of the results. 5.7 and 5.8, the stored proposals, the packages and the results in the plugin; 5.10 and 5.11, the optional mount of a proposals directory and the how-tos. 5.9, the Experiments section in Chromium through the Backstage proxy. 6.1, the full run on kind; 6.2, the demo of the eleven acceptance points. 6.3 and 6.4, the documentation; 6.5, the independent review ([record](../explanation/reviews/experiment-proposals.md)). Left: 6.6, the experiment gate, for the operator |

Every bead of the MVP is closed. Of the 60 beads of the change, `tgt-xp-1`, `tgt-xp-2`,
`tgt-xp-3`, `tgt-xp-4` and `tgt-xp-5`, Slices 1 to 5, whole, are closed, with `tgt-xp-6.1` to `tgt-xp-6.5`. Two are open: 6.6 and the epic of Slice 6. `bd ready` gives
the next ones.

Gate 1 packet merged to `main` on 2026-12-29 (pull request 1). The operator allowed pushing.

## Verified, and not

Run in cloud sessions (4 logical CPUs, shared), the MVP on 2026-12-30 and the experiment proposals
on 2026-12-31. A row is what was seen on its day, on the tree of that day: nothing here says that it was
run on the tree of this page.

On 2026-12-30, every row but the benchmark was run again after the resolutions of the review of the MVP;
the smoke test one commit before its documents. The benchmark was not: its row is that of the tree the
review read. What a row adds of 2026-12-31 is dated in it:

| Command | Result |
|---|---|
| `mise run check` | passes: commits, front matter, shellcheck, OpenSpec, format, clippy with `-D warnings`, tests, `cargo deny`, the plugin and the test application |
| `mise run demo -- --no-serve` | 10 points of brief §15 `ok`, point 10 `not run`, exit 0. Point 1 reads a fixture from the mock catalog three entities to a page: 16 requests a run, every one but the first of each pass with a cursor |
| `mise run demo` | 10 points `ok` and point 10 `proxy`, not `ok`: through the proxy of the test application, `401` without a credential, `404` to a `POST`, the service saw `GET` only, and the page of the plugin answers. The demo draws no view, and the two views were not looked at by a person in that run |
| `mise run e2e` | 13 tests pass in Chromium, through the proxy, against a real `target serve`. On 2026-12-31, with four more for the Experiments section, it passes as point 10 of the demo below |
| `mise run live-test` | 21 checks pass against the catalog backend of the test application (Backstage 1.58.0, SQLite) |
| `mise run fixtures` | passes, the oracle in Python included, on fourteen shape fixtures |
| the full-size test, `cargo test --release -p target-cli --test generated_large -- --ignored` | passes in 41 s: the invariants of brief §11 at 10,000 entities. `mise run check` runs the same checks at 2,000 entities; the full size is in no task and not in CI |
| `mise run bench` | runs; its numbers agree with the committed baseline within the noise of the machine |
| `mise run image`, `mise run smoke` | the image builds; 13 checks passed on the kind cluster, with the store creating its directories `0700` and its files `0600`. On 2026-12-31, with the proposals directory: 17 checks pass |

On 2026-12-31, for the experiment proposals, before the README of the package had its log, its status and
its clean-up, but for the last row:

| Command | Result |
|---|---|
| `mise run demo-proposals -- --plugin --kind` | points 1 to 10 `ok`, point 11 `FAIL`, exit 1. In the second of its three Litmus runs, the engine just applied already had a status, `engineStatus: stopped`, where the test expects none. `mise run litmus-run` alone, right after, passed whole. The operator had written the end of the deletion on the engine of the same name just applied again, which starts nothing. The test now accepts that status there, and still wants no pod and no result ([Litmus confirmations](../explanation/studies/litmus-confirmations.md#the-full-run)) |
| `scripts/litmus/attempts.sh` | 66 runs on a kind cluster made for it, of packages that differ in `attempts` alone. One replica read `supports` in 18 of 33, two replicas in 33 of 33 ([Litmus confirmations](../explanation/studies/litmus-confirmations.md#attempts-of-a-check)). After it, the default of a draft moved from 3 attempts to 1 ([ADR 0027](../explanation/decisions/0027-http-probes-get-only.md#amendment-one-attempt-a-check)) |
| `mise run litmus-run`, with the README that follows the log and cleans up | 9 checks pass: the three runs read as before, and nothing of the package is left after its clean-up. Two attempts before it stopped at the third run, on a check of the script that looked for a line that run does not log. Not run whole by the script: a run that a failed hypothesis probe aborts, whose log was followed by hand |
| `mise run litmus-run`, at 44590a3, the first run through the reader that shows the workloads | 9 checks pass. Two replicas and one replica read `supports`, and both results name the deployment `hub-selector`, whose pods were deleted; the second start reads `inconclusive`, deleted nothing and names none |
| `mise run demo-proposals -- --plugin --kind`, at 44590a3 | the eleven points `ok` in one run. After the last corrections, points 1 to 9 again and the browser tests, not point 11: they change no golden package and no reading of a ChaosResult |

On 2026-12-31 the product findings of the independent review of the change were corrected (task 6.5): the
bounds of a reason, of a file and of a directory, an errored run read as `inconclusive`, the workloads
Litmus says it selected, a stored result refused when it denies itself, and the names the export takes. The
reviewer read these corrections again and found three more defects, corrected since. **Those last corrections, and
those on the documentation, were not re-reviewed** ([the record](../explanation/reviews/experiment-proposals.md)). What the worst directories found cost, 1,000 files of 262,144 bytes and a
sound proposal beside them, in a release build on the shared machine of the session. Before is
`target proposal status` without the sound proposal; the service was not measured before:

| Each file holds | `proposal status` before | `proposal status` after | `GET /api/v1/proposals`, two requests at once, after |
|---|---|---|---|
| empty probes | stopped at 40 s | 0.3 s, 15 MiB | 0.3 s, 27 MiB |
| long unknown fields | 13.5 s, 4,678 MiB | 0.1 s, 38 MiB | 0.1 s, 71 MiB |
| a list of 131,000 numbers | 68.4 s, 15 MiB | 4.2 s, 14 MiB | 4.2 s, 23 MiB |
| a title as long as the file | 3.3 s, 760 MiB | 0.2 s, 57 MiB | 0.2 s, 109 MiB |
| a list of 43,000 environments | 32.1 s, 5,672 MiB | 1.1 s, 159 MiB | 1.3 s, 313 MiB |

The sound proposal, first by name, was listed in each. With 1,000 files of 16,700 bytes, which fill the 16 MiB
too, the slowest took 4.3 s. The re-review of the same day found a larger answer: 129 unknown fields a file,
of combining accents that are escaped, gave 119 MB each, and ten clients that read 15 bytes and wait held the
service at 1,612 MiB, over the 1 GiB limit of the manifests. The reasons listed for a directory are bounded since.
The same directory gives 1.4 MB and holds the service at 72 MiB with ten such clients, and a quick client beside them
is answered in 0.3 s. With ten of them, the long titles hold 221 MiB and the long lists of environments 361 MiB.

Not verified, by anyone, anywhere in this repository:

- **A real catalog, beyond one ingest.** One was ingested and its coverage and label counts
  read ([Data gate](../explanation/reviews/data-gate.md)). No ranking, label threshold or
  dossier was compared with what its owners know, and the service never refreshed from it.
- A PostgreSQL-backed catalog; a catalog over HTTPS or behind a gateway; a catalog that needs
  more than one page from a real backend (the mock catalog paginates, in the tests and in the
  demo; the test application holds 18 entities).
- The resolutions of the review findings, by anyone independent of their author.
- A Backstage other than 1.58.0 on the new frontend system; a sign-in other than the guest's;
  a browser other than Chromium; a neighbourhood of 500 elements drawn in a browser.
- Anything at 50,000 entities. Concurrent requests. An unloaded machine.
- The service inside the image: no latency, no memory. The memory of the service during a
  refresh, in or out of the image.
- Whether the NetworkPolicy is enforced. A cluster other than kind, a volume other than its
  local path, an architecture other than x86-64.
- `mise run smoke` and `mise run bench` in CI: neither is in a workflow.
- That structural metrics on declared data say anything about real incidents (R2).

## Experiment proposals, Phases 0 to 3

The change of [the change brief](../explanation/brief-experiment-proposals.md), as it stands on
2026-12-30, after Gate 3 approved it. Of the design, the contract is built: types,
readers, writer, id, digest, validation and JSON Schema, in `crates/target-proposal`, and
`target proposal validate`; so is the generation of a draft, in `crates/target-core`, and
`target proposal draft`, with three catalog fixtures; so is the export, in `crates/target-litmus`, and
`target proposal export`; so are the results and the computed status: `target result attach`, the reader
of a proposals directory, the comparison of a stored origin with the snapshot, and
`target proposal status`. The route `/api/v1/proposal` answers a draft, a refusal or a stored
proposal, `/api/v1/proposals` the stored proposals, `/api/v1/proposal/package` a package and
`/api/v1/results` the results; the OpenAPI document holds the schemas of a proposal and of a result. The dossier panel shows them in its
Experiments section. `deploy/kubernetes/proposals` mounts a proposals directory read-only, for an overlay that
asks for it.

Done:

- Phase 0: the MVP plan archived, so that `openspec/specs/` is the baseline; the change brief
  registered; ADR 0017 drafted.
- Phase 1: four studies, each with its spike under `spikes/`:
  [Litmus operator mode](../explanation/studies/litmus-operator-mode.md),
  [Litmus pod deletion semantics](../explanation/studies/litmus-pod-delete-semantics.md),
  [proposal contract mechanics](../explanation/studies/proposal-contract-mechanics.md) and
  [workload hints and downloads](../explanation/studies/workload-hints-and-downloads.md); and
  the count of workload hints, `mise run hints-count`
  ([Count the workload hints](../how-to/count-workload-hints.md)), which since the review also
  counts the declared label selectors by shape.
- Phase 2: the design, since moved into the sections of the [architecture](../explanation/architecture.md)
  it changed, ADRs 0017 to 0028, **approved** at Gate 3, 0022 to 0025 and 0027 subject to task 3.3,
  since run, and risks R35 to R50. The register now ends at R63.
- Phase 3: the change `experiment-proposals`: four new capabilities, `http-api` and
  `topology-visualization` modified; 54 tasks, each one bead (`tgt-xp-…`). The delta prepared
  on `graph-analytics` was removed at the gate.
- The independent review of Gate 3 and its resolutions: risks R51 to R59, the specs, ADRs
  0022 to 0025, 0027 and 0028, the plan and the beads amended
  ([reviews/gate-3.md](../explanation/reviews/gate-3.md), section 4).
- Gate 3, answered on 2026-12-30, and its record, task 1.1: [build brief](../explanation/brief.md)
  §2 amended as ADR 0017 states; the hypothesis kind renamed `replica-tolerance`; a forced
  termination left out of the fault; a draft for an API under a label other than `shared-api`,
  a draft for a Resource under `shared-resource` and a refusal as YAML over HTTP removed from
  the first iteration ([reviews/gate-3.md](../explanation/reviews/gate-3.md), "Outcome"). The
  README, `CLAUDE.md` and the boundaries of the architecture followed on 2026-12-31, once it was built.

Run, in the spikes, on throwaway kind clusters and outside the repository's workspace:

- Litmus 3.33.0 in operator mode: an engine created stopped, started, aborted, completed;
  pod deletion on a Deployment, `Pass`, under the published rules and under a reduced set;
  a failing probe with and without `stopOnFailure`, in mode `Continuous` and in mode `SOT`;
  `annotationCheck` stored and without effect. The logs and the exported ChaosResults are in
  `spikes/litmus-semantics/samples/` and `spikes/litmus-operator-mode/samples/`.
- The YAML writer against two independent readers, the schema generation, the dependency
  rule broken eleven ways and caught, canonical JSON compiled outside the core.
- The annotation rule of the Backstage Kubernetes plugin, `raw` across a re-ingest, the proxy
  on YAML, JSON and binary bodies.
- `mise run hints-count`, on catalogs written for its test only.

Not run, by anyone:

- **The change on real data.** The contract, the generation, the export, the results, the status, their
  five commands, the routes and the views were run on the fixtures only: no draft was made from the
  real catalog.
- **The count of hints on the real catalog.** The operator has not shared it (R39). It is
  still asked. A count shared on 2026-12-31 was of the anonymised `real-catalog`, recognised by its snapshot id:
  its zeros say nothing, and the script now refuses such a snapshot.
- **The record of Gate 3**, by anyone but its author: the edits to the specs, the design, the
  plan, the ADRs and the build brief were reviewed by nobody.
- **Ran, output not kept**, and not run again: the experiment log of the run with
  `annotationCheck`.
- A `Fail` with every probe passed: not obtained by task 3.3, and unreachable as the source is
  read. Not run either: the reduced Role on a StatefulSet or a DaemonSet, two engines on one
  selector, `labelMatchMode: intersection` in an experiment.
- Any GitOps controller (R50, R48).
- The package on a cluster other than the kind clusters of the harness.
- git-sync as a way of bringing a proposals directory to the container (R42). The ConfigMap is run by
  `mise run smoke`; a volume was run once by hand, on kind.
- The Mermaid diagrams of the architecture in a browser.

**The version.** The workspace is at 0.3.1, the latest tag, and `target --version` prints
`target 0.3.1` (task 1.11; Gate 3, decision 15; R59). The golden files were written again by their own tests: only the tool version differs. The
recorded answers of the plugin and the hand-written proposals of `fixtures/proposals` still
say 0.2.0, the version they were made at. The binary built at the tags `v0.1.0` and `v0.2.0`
says 0.1.0 in both cases, and the one built at `v0.3.0` says 0.2.0: those tags changed no
version. From the next tag on, `cog bump` sets the version before it commits
(`scripts/set_version.sh`, a pre-bump hook of `cog.toml`); that hook was not yet run by a bump.

### What the runs of task 3.3 changed

[Litmus confirmations](../explanation/studies/litmus-confirmations.md) holds every item of the
task with its manifest and its output, on Litmus 3.33.0 and a kind cluster, 2026-12-30.

| Page | Change |
|---|---|
| ADR 0022 | `labelMatchMode` goes on `spec.selectors.workloads[]`, not on `appinfo` |
| ADR 0023 | from read to ran: the union, the rounding down, the budget not consulted, the two other kinds, eight rules; a failed probe does not exclude one more deletion |
| ADR 0024 | nothing contradicted |
| ADR 0025 | a run aborted from outside has its precondition `Passed`; a result stopped by its precondition keeps its labels; the pair is no longer pending |
| ADR 0027 | a failed hypothesis probe stops the run 0.1 to 14.5 s later, not at once |
| `litmus-export` | the refusal of the two other kinds no longer says that no run covered them; a new requirement, the README on disruption budgets |
| `execution-results` | the shape of `stopped-outside`, and "no probe failed" in place of "no probe evaluated" |

It raised two questions, settled in the [Gate 3 packet](../explanation/reviews/gate-3.md): a run that
deleted nothing reads `inconclusive` (decision 2), and `deployment` stays the only workload kind
exported (decision 13), although the two others were run and passed.

## Slice 2, as it stands

- The analysis of one snapshot: projections D and U, every metric of brief §6, the labels with
  their evidence, what-if removal, snapshot diff and the dossier, each in `table`, `json` and
  `md`, byte-identical on any number of threads.
- Held by the fourteen shape fixtures and their oracle, by golden dossiers, and by the invariants of
  brief §11 on the generator of `generated-large`
  ([fixtures/README.md](../../fixtures/README.md)): at 2,000 entities in `mise run check`, at the
  full 10,000 entities and 40,000 declared relations in a test that `check` leaves out.
- Every blast radius, an upper bound, and every exposure is counted at once over the condensation, as rows of bits;
  one traversal per node stays the definition, and every count is tested against it
  ([architecture.md](../explanation/architecture.md) §6).
- The [performance baseline](../explanation/studies/performance-baseline.md), on a shared 4-core machine, at
  10,000 entities. On `generated-large`: ingest 1.19 s and 288 MB; every command that reads a
  snapshot between 0.25 and 0.44 s, with a peak of 96 to 152 MB; loading and checking the
  snapshot 0.16 s of each; the whole analysis 0.13 s on one thread, betweenness 0.05 s of it.
  On `generated-dense`, one cycle of 1,738 nodes: the analysis 2.19 s on one thread, 2.07 s of
  it betweenness, and 0.69 s on four.
- The one budget the design states, the analysis of a 10k/40k catalog in about 1 s, is met
  except on `generated-dense` on one thread. No other threshold is set.

## Slice 3, as it stands

- `target serve`: one read-only process, `GET` only, a bearer token from `TARGET_API_TOKEN` and
  loopback only without one, problem documents (RFC 9457) for every refusal, one JSON log
  record per request and per refresh. It reads the catalog again on an interval and keeps the
  previous snapshot when a refresh fails or collapses.
- The endpoints under `/api/v1`: `snapshots`, `snapshots/diff`, `coverage`, `targets` (sorted,
  filtered, paged by a cursor bound to its snapshot), `dossier` (JSON or Markdown),
  `graph/neighborhood` (at most 500 elements), `graph/path`, `graph/overview`, `whatif` and
  `openapi.json`. A JSON body is the document the matching command prints.
- The contract: [openapi/target.openapi.json](../../openapi/target.openapi.json) is generated from
  the handlers and from the response types, served at `/api/v1/openapi.json` and committed.
  `mise run check` fails when the two differ, when a route is served and not described or the
  reverse, or when a real response of a fixture does not validate against its schema;
  `mise run openapi` writes the copy. The plugin's types are generated from that file.
- Measured at 10,000 entities on `generated-large`: ready in 0.32 s, 100 MB once ready and
  142 MB after 640 requests; a page of 50 targets in 27 ms at the median, a dossier in 9 ms, a
  what-if in 93 ms, and in 163 ms with betweenness recomputed, which the service does on one
  thread (2.3 s on `generated-dense`).
- Of spec `http-api`, "Single read-only container": both scenarios are held on the image, in
  the kind cluster, by `mise run smoke` ([harness.md](harness.md), "Deployment smoke test"),
  which is not part of `check` and not in CI. "Empty volume, then restart" is also held on a
  plain process by `mise run check`.

## Slice 4, as it stands

- `plugins/backstage-plugin-target`, a frontend plugin on the new frontend system of Backstage
  1.58.0, installed in the test application of `backstage/`. One navigation entry, TARGET, and
  two views. It calls the API through the Backstage proxy only, with `GET`, and never holds the
  TARGET token; its types are generated from the committed OpenAPI document.
- Targets: the table the API ranks, sorted, filtered by facets and paged by the API, never in
  the browser; the dossier of the selected target with its Markdown form; a what-if from it, up
  to 50 removals.
- Topology Explorer: the neighbourhood the API returns for one entity, on a Cytoscape canvas and
  as text, with expansion, truncation said, direction and class filters, path highlighting and
  grouping by declared system and domain; without an entity, a search field and the overview.
- Both views state the snapshot and the excluded types, stay on one snapshot, and say in text
  when the service is unavailable, refuses the credentials or no longer holds the snapshot.
- Held by component tests on recorded answers of `target serve` (`mise run plugin`, in `check`)
  and by `mise run e2e`: Chromium, the proxy and `target serve`, all real, in about a minute, in CI after the live test ([harness.md](harness.md), "End-to-end browser test").
- The API gained, for the plugin: `listLimit` on the dossier, the facets and the bounded groups
  of a targets page ([architecture.md](../explanation/architecture.md), section 7).
- Not held in a browser: a refresh while a view is open (the service loses a snapshot in the
  test by being started on another data directory), and what the harness lists as left to the
  component tests.

## Slice 5, as it stands

- `mise run demo` (`tgt-5.1`): the eleven acceptance points of brief §15 on fixtures, one line
  per point, then the service and the test application until Ctrl-C. `--no-serve` stops before
  the service and is what CI runs: there, point 10 is "not run".
- What the demo does not show, said by its own lines since the review. Point 1: the pages are
  those of the mock catalog, three entities to a page; no real catalog API of more than one
  page was ever read. Point 10: the demo checks the proxy and says `proxy`, not `ok`; the two
  views are driven by `mise run e2e`, which the demo does not run. Counted honestly, the demo
  alone shows ten points and half of the eleventh; `mise run e2e` shows the other half.
- The performance baseline (`tgt-5.2`): [studies/performance-baseline.md](../explanation/studies/performance-baseline.md),
  with the output of `mise run bench` committed beside it, before and after the two
  optimisations made while it was recorded.
- The image and the manifests (`tgt-5.3`): the `Dockerfile`, `deploy/kubernetes`, and
  `mise run smoke`, which deploys them on the kind cluster beside a stand-in catalog and holds
  the two scenarios of "Single read-only container".
- **Open decision, the image.** Its binary is linked statically against musl and measured about
  twice as slow as the glibc binary of the baseline: `targets --threads 1` at 10,000 entities
  in 759.8 ms against 410.0 ms, and no faster on four threads. Keep musl, take another
  allocator (a new dependency), or ship a glibc binary on a small base image (no longer
  static): nothing is implemented and nothing is recommended
  ([the study](../explanation/studies/performance-baseline.md), "The image"; R26).
- The documentation (`tgt-5.4`): the [README](../../README.md), this page,
  [architecture.md](../explanation/architecture.md) corrected to what is built, [risks.md](../explanation/risks.md) with the
  open notes of the implementation (R26 to R33).
- The independent review (`tgt-5.4`): [reviews/mvp.md](../explanation/reviews/mvp.md) has the verdict per
  point, each finding with its resolution and its commit, and what the reviewer did not check.
  What changed with the resolutions:
  - the demo ingests a fixture from the mock catalog three entities to a page, twice, in both
    modes (M1); it asserts that two components of one owner and one system are joined by no
    declared dependency path and are two islands once what they share is removed (m2); it says
    `proxy` for point 10 (m1);
  - a what-if marks the members of an island or of a cycle that have an excluded type, in the
    JSON, the table, the Markdown and the plugin, and says that sizes count them; the what-if
    response type changed, and the OpenAPI document with it (m3);
  - `fan-out`, a shape fixture added then, carries "Fan-out hub" under the default thresholds,
    with a scenario added to spec `graph-analytics` (m4);
  - the coverage report says "Snapshot first read from": a snapshot names the source and the
    tool version of its first ingest only (m6, R34);
  - the store creates its directories `0700` and its files `0600` on Unix (m7).
- **Recorded, not fixed (m5, R9).** Under the default thresholds, 3,001 of the 9,066 targets
  of `generated-large` carry "Potential SPOF", 832 "Fan-out hub" and 561 "Fan-in hub". The
  floor of "Potential SPOF" is an absolute 5 with no rank condition. A rank condition would
  change the rule of a label: a decision for an ADR, not taken. The data gate asks the
  operator to read the label counts first.

## Open notes

Each is a row of [risks.md](../explanation/risks.md), checked in the code on 2026-12-30:

- The snapshot store takes no lock: two ingests at once on one data directory are not
  excluded (R27). Files left in `tmp/` by an interrupted write are never removed (R28).
- The NetworkPolicy is applied by the smoke test and its enforcement is not tested (R29). The
  smoke test is in no CI workflow (R30).
- A snapshot names the source and the tool version of its first ingest only (R34). The default
  label thresholds over-flag the generated catalog (R9).
- Betweenness on one thread is more than twice the figure of the graph engine study (R31). The
  service recomputes what-if betweenness on one thread (R32).
- The memory of the service during a refresh is not measured: the 1 Gi limit of the manifests
  is room left, not a measured bound (R33).
- `cog bump` tags a version and does not write it in `Cargo.toml`: each release needs the edit by
  hand (R59). A snapshot ingested before task 1.11 names tool version 0.1.0.

## Documentation

On 2026-12-30, after the a2p model: every page of `docs/` is in one of the four Diátaxis sections.
Seven tutorials on fixtures, the last from a label to the result of a recorded run, how-to guides for users, operators and contributors, a reference page
per interface, and the explanation pages that existed before. `mise run check-docs` holds the
layout and the front matter, and `mise run docs-build` builds the site, strictly
([Write documentation](../how-to/write-documentation.md)). Not done and not verified:

- Nobody but its author is recorded as having followed a tutorial or a guide.
- On 2026-12-31 the commands of the seventh tutorial, of the three guides on proposals and results and of
  the proposal section of the [command line](cli.md) were run as written, and their output compared. Not
  run: `mise run hints-count` on a real catalog, and the commands that apply, start, stop and export on a
  cluster of the operator.
- The guides for a real catalog, a real Backstage and a real cluster were run on the stand-ins of
  this repository only; each says so.
- The site is published: on 2026-12-31 <https://chussenot.github.io/target/> answered 200 for the page the
  plugin links to. A page added on a branch is there once the branch is merged to `main` and the workflow
  `docs.yml` has run. No page of the published site was compared with its source.
- `mise run docs-build` is not part of `mise run check`.

## Toolchain (checked 2026-12-30)

The pins are in [`mise.toml`](../../mise.toml). Two are repeated here, and `mise run lint-scripts`
fails when they disagree:

| Tool | Version |
|---|---|
| rustc / cargo | 1.100.1 (pinned) |
| Backstage (test application and plugin) | 1.58.0 |

Backstage 1.58 needs Node ^24.15 or ^26.13.

The harness (pinned tools, CI, session hook, kind, Backstage test application) was adapted
from a2p on 2026-12-29: [harness.md](harness.md).
