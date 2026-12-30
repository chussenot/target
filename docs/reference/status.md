---
title: Status
description: Where the work stands. Updated at the end of every session.
audience: everyone
status: active
updated: 2026-12-30
---

# Status

**Stage:** F, MVP verification. Slice 5: the demo (`tgt-5.1`), the performance baseline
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

Every bead is closed.

Gate 1 packet merged to `main` on 2026-12-29 (pull request 1). The operator allowed pushing.

## Verified, and not

Run on 2026-12-30 in a cloud session (4 logical CPUs, shared). Every row but the benchmark
was run again after the resolutions of the review, on the tree of this page; the smoke test
one commit before its documents. The benchmark was not: its row is that of the tree the
review read:

| Command | Result |
|---|---|
| `mise run check` | passes: commits, front matter, shellcheck, OpenSpec, format, clippy with `-D warnings`, tests, `cargo deny`, the plugin and the test application |
| `mise run demo -- --no-serve` | 10 points of brief §15 `ok`, point 10 `not run`, exit 0. Point 1 reads a fixture from the mock catalog three entities to a page: 16 requests a run, every one but the first of each pass with a cursor |
| `mise run demo` | 10 points `ok` and point 10 `proxy`, not `ok`: through the proxy of the test application, `401` without a credential, `404` to a `POST`, the service saw `GET` only, and the page of the plugin answers. The demo draws no view, and the two views were not looked at by a person in that run |
| `mise run e2e` | 13 tests pass in Chromium, through the proxy, against a real `target serve` |
| `mise run live-test` | 21 checks pass against the catalog backend of the test application (Backstage 1.58.0, SQLite) |
| `mise run fixtures` | passes, the oracle in Python included, on eleven shape fixtures |
| the full-size test, `cargo test --release -p target-cli --test generated_large -- --ignored` | passes in 41 s: the invariants of brief §11 at 10,000 entities. `mise run check` runs the same checks at 2,000 entities; the full size is in no task and not in CI |
| `mise run bench` | runs; its numbers agree with the committed baseline within the noise of the machine |
| `mise run image`, `mise run smoke` | the image builds; 13 checks pass on the kind cluster, with the store creating its directories `0700` and its files `0600` |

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

## Slice 2, as it stands

- The analysis of one snapshot: projections D and U, every metric of brief §6, the labels with
  their evidence, what-if removal, snapshot diff and the dossier, each in `table`, `json` and
  `md`, byte-identical on any number of threads.
- Held by the eleven shape fixtures and their oracle, by golden dossiers, and by the invariants of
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
  and by `mise run e2e`: Chromium, the proxy and `target serve`, all real, 13 tests in about
  40 s, in CI after the live test ([harness.md](harness.md), "End-to-end browser test").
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
  - `fan-out`, an eleventh shape fixture, carries "Fan-out hub" under the default thresholds,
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
- No release was cut: the version is 0.1.0, there is no tag and no changelog file yet.

## Documentation

On 2026-12-30, after the a2p model: every page of `docs/` is in one of the four Diátaxis sections.
Six tutorials on fixtures, how-to guides for users, operators and contributors, a reference page
per interface, and the explanation pages that existed before. `mise run check-docs` holds the
layout and the front matter, and `mise run docs-build` builds the site, strictly
([Write documentation](../how-to/write-documentation.md)). Not done and not verified:

- Nobody but its author is recorded as having followed a tutorial or a guide.
- The guides for a real catalog, a real Backstage and a real cluster were run on the stand-ins of
  this repository only; each says so.
- The workflow `docs.yml` never ran on a runner, and GitHub Pages is not enabled: the site was
  built in a cloud session only and is published nowhere.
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
