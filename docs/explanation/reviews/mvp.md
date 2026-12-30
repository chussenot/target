---
title: MVP review record
description: The independent review of the MVP against the eleven acceptance points of brief §15, its verdict, each finding with its resolution and commit, what was recorded instead of fixed, and what the reviewer did not check.
audience: maintainers
status: findings-resolved-not-re-reviewed
updated: 2026-12-30
---

# MVP review

**Date:** 2026-12-30. **Bead:** `tgt-5.4`. **Tree reviewed:** `703ff9e` on
`cc/bold-lovelace-des7vf`.

**Outcome: no blocker.** Nine of the eleven acceptance points of [brief](../brief.md) §15 were
found met, two partly met. One major and seven minor findings: six are resolved in code, tests
or the demo, one by documentation and one wording change, one is recorded and not fixed (m5).

**The resolutions below were not re-reviewed by the independent reviewer.** They were written
after the review, by the author of this record, and checked only by the commands of the last
section. Until a second pass says otherwise, "resolved" here means "changed and tested by the
one who changed it".

## 1. Scope

The review asked one question: does `mise run demo` show the eleven points of brief §15, on the
fixtures and through a real proxy path, and does what the repository says of each point hold?

The reviewer started from a fresh context, wrote none of the code and none of the documents,
and edited nothing: its output was a verdict per point and a list of findings, each with the
file and line it rests on. This record transcribes them; the references are those of the tree
reviewed.

## 2. Verdict, as the reviewer gave it

| Point of brief §15 | Verdict | Findings |
|---|---|---|
| 1. Ingestion of a paginated catalog into a snapshot, idempotent across two runs | partly met: idempotent, yes; paginated, shown nowhere outside one in-process test | M1 |
| 2. A coverage report that finds the dangling relation, the multi-provider API and the excluded library | met | |
| 3. A typed, directed graph in which ownership creates no path | met; the demo's assertion did not test it | m2 |
| 4. Ranked targets with labels and evidence | met | m4, m5 |
| 5. Cluster coupling on the bridge fixture; a cycle on the cycle fixture | met | |
| 6. A potential SPOF on the shared-database fixture, with its upper-bound blast radius by system and owner | met | m5 |
| 7. A dossier in JSON and Markdown | met | |
| 8. A what-if removal with a before and after comparison, the snapshot unchanged | met | m3 |
| 9. Byte-identical output across two runs on the same snapshot | met | |
| 10. The Targets view and the Topology Explorer in Backstage, through the proxy with GET only | partly met: the demo asserts the proxy only; the two views are driven by `mise run e2e`, which the demo does not run | m1 |
| 11. A recorded performance baseline on the large fixture | met | |

The column of findings is this record's reading of which finding touches which point; the
reviewer attached M1 to point 1 and m1 to point 10, and gave the others without a point.

## 3. Findings and resolutions

### M1 (major). No paginated ingest outside one in-process test

**Finding.** Point 1 asks for "ingestion of a paginated catalog". The client asks for 500
entities a page (`crates/target-cli/src/catalog/mod.rs:9-10`), the test application holds 18,
and the `mock_catalog` example served 500 to a page: neither the demo nor `mise run live-test`
ever read a second page. Only `crates/target-cli/tests/catalog_client.rs:124`, against the
in-process mock, followed a cursor. Yet `scripts/demo.sh:208`, `scripts/demo.sh:461` and
`docs/demo.md:54` said that the live test reads several pages.

**Resolution.** Commits `ca041d6` and `b2b7312`.

- The mock catalog program (`crates/target-cli/examples/mock_catalog.rs`) takes `--page-size`,
  says the address it bound, and logs one line per request, without a header, a cursor or an
  entity.
- In both modes, so also in CI, the demo starts it on a loopback port the system picks, serves
  `shared-database` (23 entities) three to a page, and ingests it twice. It fails unless: the
  snapshot id is the one the file gave; the second run finds the snapshot stored; one snapshot
  file exists; each run made more than two requests (two passes, so more than one page a
  pass); the mock received exactly the requests the two runs count; and every request but the
  first of each pass carried a cursor. Seen on the final tree: 16 requests a run, 28 of the 32
  with a cursor.
- A test holds the same on the command, without the demo:
  `a_catalog_of_several_pages_ingested_twice_is_one_snapshot_with_the_id_of_its_file`
  (`crates/target-cli/tests/ingest.rs`).
- The three sentences are corrected: the live test reads 18 entities in one page.

**Not done, on purpose.** The catalog client has no page-size flag: the architecture gives it
none ([ADR 0004](../decisions/0004-catalog-access.md) fixes `limit=500`), and the page is the
server's to cut. **Still true after the fix:** no real catalog API of more than one page was
ever read. Pages are followed against the mock catalog only.

### m1. Demo point 10 asserts the proxy only

**Finding.** `scripts/demo.sh:476` printed `ok` for point 10 after checking the proxy with
curl. The demo draws no view.

**Resolution.** Commit `b2b7312`. With the service, the line of point 10 now reads `proxy`,
not `ok`, and says: the proxy half only; the views are driven in Chromium by `mise run e2e`,
not run here. Without the service it stays `not run` and says that neither half ran. The demo
still does not run `mise run e2e`. [STATUS](../../reference/status.md) and [demo.md](../../how-to/run-the-demo.md) count it
that way: ten points `ok` and one `proxy`, or ten `ok` and one `not run`.

### m2. The assertion of point 3 would pass with ownership in the projection

**Finding.** `scripts/demo.sh:238` checked that `db` has an exposure of 0. `db` owns nothing
and is part of a system; an ownership edge into the projection from the owned side would have
left that assertion green.

**Resolution.** Commit `b2b7312`. The demo now takes `o1` and `o2` of `shared-database`, which
declare one owner (`team-orders`) and one system (`orders`), checks that the snapshot holds
their four ownership and containment edges, and fails if either is in the impact or in the
exposure of the other.

**A departure from the wording of the finding.** The reviewer proposed to assert that the two
"sit in different islands". In the whole graph they do not: both require `db` and both are
required by `w`, so one island holds them, rightly. The demo asserts it where it is true and
discriminating: in the what-if without `db` and `w`, the island of six becomes four islands of
one node, `o1` and `o2` among them, although their group and their system are still there.

### m3. A what-if listed an excluded-type node as a plain island member

**Finding.** `crates/target-core/src/whatif/document.rs` listed a library among the members of
an island, unmarked, and counted it in the island size without saying so, against
`openspec/changes/target-mvp/specs/graph-analytics/spec.md:228` ("masked nodes marked").

**Reproduced first.** `an_excluded_type_member_of_an_island_or_of_a_cycle_is_marked`
(`crates/target-core/src/whatif/tests.rs`), on `svc → lib → db` with `lib` a library, did not
compile against the document type, which had no place for the mark.

**Resolution.** Commits `578ab33` and `bcbe877`.

- JSON: a group that changes carries `excludedTypeMembers`, the refs of its members of an
  excluded type (a count and a sample, as `members`); every group size carries
  `excludedTypeMembers`, their number. Cycles share the type and gain the same.
- Table and Markdown: the line of the group names them ("; 1 of an excluded type: ..."), a
  group of the reduced graph says "(3 nodes, 1 of an excluded type)", and each of the two
  sections says once that a size counts every member, nodes of an excluded type included.
- The plugin says the same in the what-if of the Targets view.
- `targets` and the dossier, checked for the same gap. `targets` already listed the
  excluded-type members of every group it names. The dossier names an island by its id and its
  size, without its members: the rule text of "Cluster coupling", which every output of the
  label prints, now says that the island, its pieces and the separated count are counts of
  nodes, nodes of an excluded type included. No number changed: U counts masked nodes, as
  reading 3 of [fixtures/README.md](../../../fixtures/README.md) already recorded.
- The what-if DTO changed: `openapi/target.openapi.json` and the plugin types are regenerated.
  Two golden dossiers of `bridge` changed by the one sentence of the rule. The recordings the
  plugin tests replay are those of the service after the change, with their ingestion times
  left as they were; one is new (`library-pass-through/whatif-db.json`).

**Not done.** The evidence of "Cluster coupling" still gives `islandSize` as one number, with
no count of excluded-type nodes beside it: the dossier says it in words, not in a field.

### m4. No fixture triggered `fan-out hub` under the default thresholds

**Finding.** `crates/target-core/tests/label_fixtures.rs:530-533` lowered the fan-out floor to
4 to see the label. Brief §7.1 asks for a fixture that triggers each label and one that does
not.

**Resolution.** Commit `14c4e22`. `fan-out`, the eleventh shape fixture: `g` requires `d1` to
`d5`, with the island of every shape fixture. Spec `graph-analytics` names the shape and gains
the scenario "Fan-out hub at the default floor"; two tests carry its name, one on the analysis
(`crates/target-core/tests/label_fixtures.rs`) and one on the expectations
(`crates/target-cli/tests/fixtures/scenarios.rs`). `expected.json` is checked by
`mise run fixtures`, its `analysis` against the oracle.
[fixtures/README.md](../../../fixtures/README.md) has the fixture and a table of which fixture
carries each label under the defaults and which does not.

**A spec changed.** The scenario and the shape were added to an approved spec, because the
fixture check takes its shapes from the conventions of that spec. Nothing else in it moved.
The `analysis` of the new fixture was emitted by the oracle, as for the other ten; the values
of the scenario can be read off the shape.

### m5. Recorded, not fixed: the default thresholds label a third of the generated catalog

**Finding.** Under the defaults, `potential-spof` is on 3,001 of the 9,066 unmasked nodes of
`generated-large`, `fan-out-hub` on 832 and `fan-in-hub` on 561. The floor of
`potential-spof` is an absolute 5, with no rank condition.

**Verified.** Measured again on 2026-12-30: `generated-large` (seed 20261229, 10,000 entities)
ingested from its file, then `target targets --format json`: 9,066 targets, label counts 3,001,
832 and 561, as the reviewer found. The top 5 percent of 9,066 nodes is rank 454; tied values
share a rank, which is how 832 and 561 targets are inside it.

**Recorded.** Commit `d4e06f1`. [R9](../risks.md) states the figures. The data gate of the
[README](../../../README.md) and of [demo.md](../../how-to/run-the-demo.md) asks the operator to read the label
counts before reading any label as a finding, and says the floors are configuration.

**Why not fixed.** A rank condition on "Potential SPOF", or a floor relative to the size of the
catalog, changes the rule of a label. That is a decision for an ADR
([ADR 0012](../decisions/0012-ranking-without-score.md), "Label thresholds"), and it was not taken.
No default moved either: the figures come from a generated catalog, and nothing is known of a
real one.

### m6. A snapshot keeps the source and the tool version of its first ingest

**Finding.** A later ingest of the same content from another source leaves the snapshot file
untouched: "Snapshot read from" can name a source the latest ingest did not use.

**Resolution, by documentation.** Commit `ea7bb9a`. [Architecture](../architecture.md) §4 says
that `catalogUrl`, `ingestedAt` and `toolVersion` are those of the first ingest, and
[R34](../risks.md) records it. One wording change, held by the test
`the_source_is_the_one_of_the_first_ingest`: the coverage report says "Snapshot first read
from", beside "Snapshot first ingested". The descriptions of the two fields say the same in
the OpenAPI document. No value changed, and no code records the source of a later ingest.

### m7. Snapshot files were world-readable

**Finding.** Files `0644` in directories `0755`, while architecture §8 says the snapshots hold
the whole catalog.

**Resolution.** Commit `d9314fd`. On Unix every directory the store creates, the data directory
included, is `0700`, and every file it writes `0600`, less the umask. Two tests
(`crates/target-cli/src/store/tests.rs`): what the store creates is private to its owner, and
a data directory that already exists keeps its mode while what is made in it is private.

**Limits.** A data directory that exists is left as it is: in the image, `/data` is a mount
point or a directory of the image, and its mode is not the store's to change. Files written by
an earlier version keep `0644`. A command run as another user on the same data directory is
now refused by the system. Nothing is encrypted. The image and the manifests (uid 65532, a
volume) were run again with `mise run smoke`: see the last section.

## 4. What the reviewer did not check

Said by the reviewer, and not checked by anyone since:

- A real catalog; a PostgreSQL-backed catalog; a catalog over HTTPS; a Backstage other than
  1.58.0.
- The two views by eye.
- The full benchmark, and every figure of `generated-dense`.
- A refresh under failure, beyond what the tests hold.
- Whether the NetworkPolicy is enforced, and the ratio between the musl binary of the image
  and the glibc binary of the baseline.
- The Rust source line by line.
- The ADRs, the studies and the specs, beyond the passages cited.
- CI on a runner.

## 5. Verified after the resolutions

Run on 2026-12-30 on the final tree of the resolutions, in a cloud session, by the author of
this record and not by the reviewer:

| Command | Result |
|---|---|
| `mise run check` | passes: commits, front matter, shellcheck, OpenSpec, format, clippy with `-D warnings`, tests, `cargo deny`, the plugin (193 component tests) and the test application |
| `mise run demo -- --no-serve` | exit 0: ten points `ok`, point 10 `not run`. Point 1: 16 requests a run, 28 of the 32 with a cursor, the snapshot id of the file |
| `mise run demo`, stopped by a signal once it waited | exit 0: ten points `ok`, point 10 `proxy`; the page of the plugin answered `200`; every process stopped. Nobody looked at the views |
| `mise run fixtures` | passes: the eleven shape fixtures agree with the oracle |
| `mise run e2e` | 13 tests pass in Chromium, through the proxy, against a real `target serve`; 7 checks |
| `mise run live-test` | 21 checks pass against the catalog backend of the test application |
| `mise run smoke` | 13 checks pass on the kind cluster: the image as uid 65532 on a read-only root filesystem ingests into its volume, and the pod restarted on the same volume serves the same snapshot. Run on the tree of commit `d9314fd`, before the documents of this record were written |
| the full-size test, `cargo test --release -p target-cli --test generated_large -- --ignored` | passes in 41 s |
| `target targets` on `generated-large` | the figures of m5 |

## 6. Not verified

- The resolutions, by anyone independent.
- The two views, by eye: the demo with the service was started and stopped by a script.
- `mise run bench` was not run again after the resolutions: no figure of the baseline was
  measured again, while the what-if document gained two fields and the store sets a mode on
  what it creates.
- The modes of the files inside the volume of the pod: the smoke test passes, and does not
  look at them. They are held by the two tests of the store, on a plain directory.
- A data directory written by an earlier version, read by this one: not tried beyond the
  reasoning that reading needs no mode the owner lacks.
- CI on a runner: nothing was pushed.
- Everything of section 4.
