---
title: Performance baseline
description: Wall time, peak memory and HTTP latency of every command and of the service at 10,000 entities, on a catalog-shaped graph and on a dense one with a large cycle, before and after the two optimisations made while recording it, against the one budget the design states; and the binary of the container image, about twice as slow, an open decision.
audience: contributors
status: complete
updated: 2026-12-30
---

# Performance baseline

Point 11 of brief §15 and the last line of brief §11: a recorded baseline on the large fixture.
It is a record, not a gate: nothing in CI compares against it.

## What is recorded

Every number below is copied from the output of `mise run bench`
([harness](../../reference/harness.md), `crates/target-cli/examples/bench.rs`), committed beside this page:

| File | Run on | Holds |
|---|---|---|
| [performance-baseline/before.txt](performance-baseline/before.txt) | commit `a25fbfe`, before any change | the commands on `generated-large`, as the benchmark then printed them |
| [performance-baseline/before-closures.txt](performance-baseline/before-closures.txt) | the tree of this page with the analysis of commit `1f523a7`: one pair of traversals per node | every measure of today's benchmark, the snapshot load already optimised |
| [performance-baseline/bench.txt](performance-baseline/bench.txt) | commit `ea049e7` | **the baseline** |

To compare a later tree: `mise run bench > new.txt`, then read the two files side by side. A
line is `name key=value ...`; a line that starts with `#` describes the run.

| | |
|---|---|
| Machine, as the container sees it | 4 logical CPUs (Intel Xeon, 2.10 GHz), 16,473,216 kB of memory, Linux 6.18.44, x86-64 |
| Shared | yes: the load average was between 1.5 and 3.5 during the runs, from other work on the same machine |
| Build | `cargo run --release --locked`, rustc 1.100.1, thin LTO |
| Tool version | 0.1.0 |
| Seed | 20261229, for both catalogs |
| A command measure | one process per run, 3 runs: the shortest wall time and the largest peak resident set (`VmHWM`) |
| A request measure | 200 sequential requests over loopback, 20 for a what-if, each on a connection of its own: median, 95th percentile by nearest rank |
| A `load.*` or `analysis.*` line | one run, in one process |

Two catalogs ([fixtures/README.md](../../../fixtures/README.md)), both generated and ingested by
the benchmark:

| | `generated-large` | `generated-dense` |
|---|---|---|
| Entities | 10,000 | 10,385, of which 10,000 Components, APIs and Resources |
| Declared relations | 40,000 | 60,626, of which 40,000 are dependencies |
| Nodes of D, unmasked | 9,615, 9,066 | 10,000, 10,000 |
| Edges of D, of D-simple | 20,825, 20,810 | 40,000, 39,650 |
| Cycles | 10, the largest of 3 nodes | 1, of 1,738 nodes |
| Members over every blast radius and exposure | 745,586 | 43,018,204 |
| Snapshot file | 22,309,988 bytes | 31,255,509 bytes |

`generated-large` is shaped like a catalog. `generated-dense` is not a likely catalog: it is
the shape the [graph engine study](graph-engine.md) timed at 10k/40k, where a blast radius per
node and betweenness cost the most.

## The targets

**The brief sets no performance target.** Its §10 is the Backstage plugin; §11 asks for
"benchmarks on the large fixture" and a baseline; §15 point 11 asks that the baseline be
recorded. The one figure the approved design states is the budget of
[architecture](../architecture.md) §6, taken from the graph engine study on a loaded 4-core
machine: "the whole catalogue in about 1 s at 10k/40k and about 16 s at 50k/200k, dominated by
betweenness. Memory was not measured."

So one line of this page can be met or not met: the analysis of a 10k/40k catalog, about 1 s.
Every other measure is recorded with **no target set**: a threshold for a command, for a
request or for memory is a decision still to take, and this page gives the numbers to take it
with.

| Measure | Baseline | Budget | |
|---|---|---|---|
| The whole analysis, `generated-large`, 1 thread | 134.3 ms | about 1 s | met |
| The whole analysis, `generated-large`, 4 threads | 114.3 ms | about 1 s | met |
| The whole analysis, `generated-dense`, 4 threads | 691.4 ms | about 1 s | met |
| The whole analysis, `generated-dense`, 1 thread | 2,185.8 ms | about 1 s, given for 4 cores | **not met** |
| The whole analysis at 50k/200k | not run | about 16 s | not measured |

Before the second optimisation below, the analysis of `generated-dense` took 6,318.3 ms on one
thread, and `target targets` on four threads 2,084.8 ms in all: the budget was not met on the
shape it was written for.

Against the study itself, betweenness is slower here than the spike was: 2,071.1 ms on one
thread on `generated-dense`, where the study measured 939 ms on one thread and 648 ms on four
for the hand-written version on its 10k/40k graph. The graphs are of the same shape and not
the same graph; the difference was not investigated.

## Commands on `generated-large`

Wall time and peak resident set; `--format json`, the output kept in memory. The size of the
output is the same before and after, byte for byte.

| Command | Before (`a25fbfe`) | Baseline | Output |
|---|---|---|---|
| `ingest --from-file` | 1,299.3 ms, 287,648 kB | 1,185.7 ms, 288,032 kB | 451 bytes |
| `coverage` | 464.5 ms, 277,116 kB | 249.5 ms, 95,964 kB | 1,914,735 bytes |
| `targets --threads 1` | 638.0 ms, 277,120 kB | 420.1 ms, 143,836 kB | 21,136,581 bytes |
| `targets --threads 4` | 588.3 ms, 276,968 kB | 381.0 ms, 152,408 kB | 21,136,581 bytes |
| `dossier` of the hub | 545.0 ms, 277,212 kB | 311.1 ms, 103,520 kB | 2,167,929 bytes |
| `whatif --remove` the hub | 631.7 ms, 277,072 kB | 407.1 ms, 125,348 kB | 286,231 bytes |
| `whatif --recompute-betweenness` | 671.6 ms, 277,160 kB | 444.7 ms, 148,196 kB | 7,273,446 bytes |
| `diff` of two snapshots | 780.6 ms, 406,152 kB | 396.2 ms, 144,996 kB | 4,462 bytes |

The hub is `resource:default/db-00001`, the target with the greatest blast radius, an upper
bound over declared dependencies.

`ingest` did not move: reading 8.2 MB of entity YAML and normalizing it is its cost, and it was
not profiled.

What every other command does first, reading the snapshot and checking its id against its
content, in the baseline:

| Step | Wall time | Resident set after |
|---|---|---|
| read the file | 12.4 ms | 26,112 kB |
| parse it | 68.1 ms | 65,064 kB |
| check the id: canonical JSON of the content, SHA-256 | 85.9 ms | 66,336 kB |
| all three, as the store does them | 157.7 ms | 68,628 kB, peak 96,352 kB |

The analysis, part by part, on one thread:

| Part | Before (`a25fbfe`) | Baseline |
|---|---|---|
| projection | 78.4 ms | 23.7 ms |
| structure: depths, cycles, islands, cut points | 3.5 ms | 3.4 ms |
| betweenness | 50.3 ms | 50.4 ms |
| one traversal per node and per direction, members and all | 33.4 ms | 34.7 ms |
| the size of every blast radius and exposure, over the condensation | | 15.0 ms |
| the whole analysis | 160.9 ms | 134.3 ms |
| the whole analysis, 4 threads | not measured | 114.3 ms |

The projection is the same code before and after. It is the first thing the process of that
measure computes; the benchmark now loads the snapshot twice before it, and the difference is
taken to be the state of the process, not the projection.

## Commands on `generated-dense`

| Command | Before the closures | Baseline | Output |
|---|---|---|---|
| `ingest --from-file` | 1,462.7 ms, 362,968 kB | 1,516.7 ms, 362,868 kB | 400 bytes |
| `coverage` | 313.8 ms, 130,800 kB | 327.3 ms, 130,688 kB | 2,252,972 bytes |
| `targets --threads 1` | 6,528.5 ms, 220,152 kB | 2,613.5 ms, 227,932 kB | 32,167,655 bytes |
| `targets --threads 4` | 2,084.8 ms, 226,496 kB | 1,180.0 ms, 244,668 kB | 32,167,655 bytes |
| `dossier` of the hub | 2,107.5 ms, 130,748 kB | 983.7 ms, 145,256 kB | 2,491,045 bytes |
| `whatif --remove` the hub | 3,278.2 ms, 165,824 kB | 1,156.9 ms, 191,980 kB | 298,907 bytes |
| `whatif --recompute-betweenness` | 4,132.4 ms, 211,864 kB | 1,734.8 ms, 232,052 kB | 13,488,547 bytes |

| Step or part, one thread | Before the closures | Baseline |
|---|---|---|
| load: read, parse, check the id | 219.6 ms, peak 152,064 kB | 222.5 ms, peak 152,020 kB |
| projection | 43.2 ms | 42.0 ms |
| structure | 5.8 ms | 4.8 ms |
| betweenness | 2,078.4 ms | 2,071.1 ms |
| one traversal per node and per direction | 2,785.6 ms | 2,680.1 ms |
| the size of every blast radius and exposure, over the condensation | | 14.9 ms |
| the whole analysis | 6,318.3 ms | 2,185.8 ms |
| the whole analysis, 4 threads | not measured | 691.4 ms |

The peak memory of the commands rose by 8 to 26 MB with the closures: the rows of bits, and on
four threads the closures and the betweenness at the same time.

## The service

`target serve` on the snapshot, no catalog to refresh from, no token, loopback. Time to ready
is from the start of the process to the first `200` of `/readyz`. A latency is from the
connection to the last byte of the answer.

| `generated-large` | Before the closures | Baseline |
|---|---|---|
| Time to ready | 279.9 ms | 323.7 ms |
| Resident set once ready | 89,240 kB | 100,068 kB |
| `targets?limit=50` | p50 23.15 ms, p95 25.04 ms | p50 26.81 ms, p95 31.14 ms |
| `dossier` of the hub | p50 8.23 ms, p95 9.07 ms | p50 9.26 ms, p95 13.91 ms |
| `graph/neighborhood`, depth 2 | p50 1.37 ms, p95 1.56 ms | p50 1.45 ms, p95 1.80 ms |
| `whatif` | p50 129.90 ms, p95 134.38 ms | p50 93.36 ms, p95 123.20 ms |
| `whatif`, betweenness recomputed | p50 195.35 ms, p95 214.32 ms | p50 163.11 ms, p95 170.77 ms |
| Resident set after the 640 requests | 137,852 kB | 142,456 kB |

| `generated-dense` | Before the closures | Baseline |
|---|---|---|
| Time to ready | 2,705.6 ms | 997.7 ms |
| Resident set once ready | 125,096 kB | 142,988 kB |
| `targets?limit=50` | p50 32.44 ms, p95 34.17 ms | p50 33.10 ms, p95 35.38 ms |
| `dossier` of the hub | p50 11.61 ms, p95 12.88 ms | p50 11.87 ms, p95 12.46 ms |
| `graph/neighborhood`, depth 2 | p50 1.38 ms, p95 1.66 ms | p50 1.51 ms, p95 2.47 ms |
| `whatif` | p50 4,263.52 ms, p95 4,330.25 ms | p50 156.48 ms, p95 160.28 ms |
| `whatif`, betweenness recomputed | p50 6,216.93 ms, p95 6,354.54 ms | p50 2,289.70 ms, p95 2,306.28 ms |
| Resident set after the 640 requests | 178,904 kB, peak 196,016 kB | 218,240 kB |

Read with care:

- The requests that read the analysis (`targets`, `dossier`, `neighborhood`) did not change
  with the optimisations; their differences between the two columns, up to 5 ms at the 95th
  percentile, are the noise of a shared machine. So is the time to ready on `generated-large`,
  44 ms longer in the baseline.
- The resident set of the service is larger in the baseline on both catalogs, by 5 MB to
  39 MB. The rows of the closures are one cause; how much the allocator keeps after the
  what-ifs was not looked into.
- A what-if that recomputes betweenness takes 2.3 s on `generated-dense`: the service computes
  it on one thread, and one-thread betweenness is 2.07 s there.

## The two optimisations

Brief §11 asks for the baseline "before any optimization". Both were made while this page was
being recorded, at the request of the operator's coordinator, which is why the numbers before
them are committed too.

**1. Reading a snapshot** (`da1369b`). Reading and checking the snapshot was most of every
command on `generated-large`: all of `coverage`'s 464.5 ms but the report, and the 277 MB peak
of every command. A throwaway profile of the old code, not reproducible from the committed
output, gave: read 26 ms, parse 120 ms, check the id 191 ms (copy of the content 18 ms, sort
9 ms, JSON tree of the content 66 ms, canonical writing 59 ms, SHA-256 the rest), 147 MB
resident after the parse and 397 MB at the peak of that program.

- The raw catalog entities, which no analysis reads, were parsed into JSON trees: 54 ms and
  85 MB of the parse. They are now kept as the JSON text they are stored as.
- Checking the id copied the content and built the JSON tree of all of it to sort its keys.
  A content read from a snapshot is in canonical form already, which is now checked without a
  copy, and the canonical JSON is written while the content is serialized.

Result, from the tables above: every command that reads a snapshot is 215 to 385 ms shorter on
`generated-large` and its peak memory goes from 277 MB to between 96 and 152 MB. The snapshot
format, the snapshot ids and every output are unchanged, byte for byte.

**2. Every blast radius and exposure at once** (`31a9578`, `ea049e7`). The analysis ran one
pair of traversals per node. On `generated-large` that is 34 ms. On `generated-dense` it is
2.7 s of traversals and 1.5 s of counting systems, domains and owners among 43 million
members. The sizes are now computed per strongly connected component, in the order of the
condensation, as rows of bits, and on a pool beside the betweenness.

Result: the whole analysis of `generated-dense` goes from 6,318.3 ms to 2,185.8 ms on one
thread, of which 2,071.1 ms are betweenness; `target targets` on four threads from 2,084.8 ms
to 1,180.0 ms; a what-if over HTTP from 4.26 s to 0.16 s at the median. On `generated-large`
the analysis goes from 160.9 ms to 134.3 ms on one thread, and `target targets` on four threads
is as fast as it was with the traversals, which ran on every thread (about 380 ms, measured
side by side six times, not in the committed files). One traversal per node remains the
definition every result is tested against.

## The image

Every number above is of the binary `cargo build --release` makes on the machine, linked
against glibc. The container image ([harness](../../reference/harness.md), "The image") holds another
binary of the same sources: built on Alpine, linked statically against musl, so that it runs
on no base image. **It is about twice as slow.**

Measured by `tgt-5.3` when the image was built: `generated-large`, the same machine, the two
binaries one after the other, 3 runs, the shortest wall time and the largest peak resident
set. The glibc column is the run made for this comparison, not the baseline above, from which
it differs by the noise of the machine.

| Command | glibc, as benchmarked | musl, as in the image | Wall time |
|---|---|---|---|
| `ingest --from-file` | 1,105.8 ms, 287,784 kB | 1,538.7 ms, 256,048 kB | × 1.4 |
| `targets --threads 1` | 410.0 ms, 138,476 kB | 759.8 ms, 107,568 kB | × 1.9 |
| `targets --threads 4` | 364.2 ms, 148,100 kB | 819.4 ms, 107,524 kB | × 2.2 |
| `whatif --recompute-betweenness` | 416.5 ms, 141,992 kB | 904.8 ms, 110,136 kB | × 2.2 |

Measured again on 2026-12-30 for this page, with the binary copied out of the image
`target:smoke` and the release binary of the same commit, each command as a process of its
own, its standard output read through a pipe, 3 runs, twice over: glibc 1,160 ms, 435 ms,
408 ms and 445 ms; musl 1,541 ms, 794 ms, 839 ms and 938 ms, in the order of the table; peak
resident set 138,156 kB against 107,300 kB for `targets --threads 1`. The same finding. These
runs are not in a committed file.

What the table says:

- The musl binary takes 1.4 to 2.2 times the wall time of the glibc binary.
- Its peak resident set is lower, by 11 % to 27 %.
- On four threads it is not faster than on one: 819.4 ms against 759.8 ms. The glibc binary
  gains 11 % from the threads.

What it does not say:

- **The cause was not measured.** The allocator of musl is the usual explanation for a
  difference of this size in a program that allocates as much as this one, and the four-thread
  line points the same way; no profile was taken, and no other allocator was tried.
- **The service inside the image was not benchmarked**: no time to ready, no latency, no
  resident set. The service lines of this page are of the glibc binary.
- Nothing on `generated-dense`: the ratio there is unknown.

**Open decision, for the operator. Nothing was implemented and nothing is recommended here.**

| Option | Gives | Costs |
|---|---|---|
| Keep musl | the image as it is: one static binary on no base image, 19.9 MB, nothing in it to patch but the binary and the CA bundle | every figure of this page about doubled in the deployed service, to be measured before it is relied on |
| Another allocator in the musl binary | probably most of the gap, to be measured | a new dependency in the shipped binary, to justify, pin and pass through `cargo deny` |
| A glibc binary on a small base image | the figures of this page | the binary is no longer static: a base image to pin by digest and to keep patched, and a larger image |

Until it is taken, [architecture](../architecture.md) §9 and [the risk register](../risks.md)
(R26) carry the finding.

## What this does not say

- Nothing at 50,000 entities and 200,000 relations: not run. The closures hold at worst one
  row of `n / 8` bytes per component, about 310 MB at 50,000 nodes, by arithmetic.
- Nothing about a real catalog: both graphs are generated.
- Nothing about the deployed service: the image holds a slower binary ("The image").
- Nothing about an ingest from a catalog over HTTP: the benchmark ingests from a file.
- Nothing about concurrent requests: they are sequential.
- The file cache was warm, and the `load.*` and `analysis.*` lines are single runs.
- The machine is shared. Two runs of the same tree differ by up to about 15 % on the short
  measures; the before and after of each optimisation differ by far more than that, the
  remarks above apart.

## Where the time is now

For whoever sets thresholds, or optimises next, in the order of what is left:

1. Betweenness: 2.07 s on one thread on the dense graph, 94 % of the analysis, and more than
   twice what the study measured for the same algorithm.
2. A what-if with betweenness recomputed in the service: one thread, 2.3 s on the dense graph.
3. Checking the id of a snapshot: 86 ms of every command, about half of the load.
4. `ingest`: 1.2 s and 288 MB, unprofiled.
5. `targets?limit=50`: 27 ms for a page of 50 rows on `generated-large`, 217 kB of JSON; 33 ms
   on `generated-dense`.
6. The binary of the image: every one of the above about doubled, if the commands measured in
   "The image" are a guide.
