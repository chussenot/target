---
title: "Performance at scale"
description: "Study 1 of the graph research brief: time and memory of TARGET on the real shape and at 50,000 entities, against the research budgets of §9."
audience: contributors
status: complete
updated: 2027-01-01
---

# Performance at scale

## Question

Which budgets of the [research brief](../brief-graph-research.md) §9 are unmet, and where do time and memory go, on
the real shape and at the scale target?

## Method

Measured on 2027-01-01 on a **shared** cloud VM: 4 vCPU Intel Xeon at 2.30 GHz, 15 GB, Linux 6.18.44. Load average
0.9 to 2.2, nothing else started by us. Commit `a3bcc66`, version 0.3.1, rustc 1.100.1, thin LTO. Nothing ran beside a measurement.
The programs are in `spikes/graph-research/`, whose `run.sh` holds the command of every raw output; `$S` is a scratch directory. "MB" is 1,000 KiB, so 1 Gi is 1,049 of them.

| Shape | Made by | Nodes of D | Edges of D |
|---|---|---|---|
| real | `fixtures/backstage/real-catalog`, 6,524 entities | 6,271 | 5,830 |
| large, dense, 10,000 | the generator, seed 20261229 | 9,615 / 10,000 | 20,825 / 40,000 |
| real, 50,000 | `grow.py`, seed 20270101: copies that share their hubs, at the density of the real one | 48,095 | 44,020 |
| real, 50,000, filled | the same, filled to 200,000 declared relations | 48,095 | 105,151 |
| large, dense, 50,000 | the generator, 200,000 relations | 48,073 / 50,000 | 104,200 / 200,000 |

The [baseline](performance-baseline.md) was reproduced first
([`bench-10k.txt`](performance-at-scale/bench-10k.txt)): this machine is about 1.35 times faster than the one it was
recorded on.

## Evidence

Kind of every number below: measured on TARGET (E4), on declared or generated graphs.

**§2.2 of the brief holds** ([`facts.txt`](performance-at-scale/facts.txt)). One count differs: 5,830 edges, where the brief has
5,831, the number stored before the projection.

**Budgets.** Times are the range of 3 runs, 2 for the image; p95 is of 200 requests, 60 for a what-if, and for the image 100 and 40.

| # | Budget | Measured at 50,000 | Verdict |
|---|---|---|---|
| 1 | analysis in memory, 4 threads, 16 s | real 311 to 338 ms; filled 621 to 786; large 632 to 661. Dense 17,061 ms, one run | met about 20 times over. Missed by 1 s on the dense shape alone, which opens nothing |
| 2 | container, a refresh included, 1 Gi at 10,000 | **at 10,000**: peak 222 MB (real), 449 MB (large), under requests | met, on stub definitions |
| 3 | `target targets`, 20 s (provisional) | 1.1 to 2.0 s with 4 threads; 3.8 s with the image binary | met |
| 4 | HTTP p95 (provisional): 250 ms, 1 s, 3 s | glibc, worst shape: 123, 61 and 668 ms. Image, 2 threads, large: 192, 90 and 1,198 ms | met |

Sources: [`phases.txt`](performance-at-scale/phases.txt), [`phases-dense.txt`](performance-at-scale/phases-dense.txt),
[`refresh.txt`](performance-at-scale/refresh.txt), [`commands-50k.txt`](performance-at-scale/commands-50k.txt),
[`commands-image.txt`](performance-at-scale/commands-image.txt), [`latency.txt`](performance-at-scale/latency.txt).

**Where time goes, one thread.** Betweenness is not the first cost on any shape that binds.

| | Load | Whole analysis | of which betweenness |
|---|---|---|---|
| real | 48.9 ms | 24.4 ms | 3.9 ms |
| large, 10,000 | 109.1 ms | 96.7 ms | 37.3 ms |
| real, 50,000 | 387.1 ms | 388.1 ms | 84.6 ms |
| filled, 50,000 | 511.9 ms | 1,114.4 ms | 560.6 ms |
| large, 50,000 | 573.7 ms | 1,018.1 ms | 399.2 ms |

**R14, peak memory of a command at 50,000.** With glibc: `ingest` 727 MB to 1.29 GB, every other command at most 851 MB, `diff` included ([`diff-50k.txt`](performance-at-scale/diff-50k.txt)). The image binary on the
large shape: `ingest` 1.26 GB, the others at most 630 MB.

**R33, peak resident memory of the service during refreshes**, `--threads 2`, one refresh a second after the other. The last two columns are two images under the same limits, two CPUs and
1 Gi, or 3 Gi at 50,000 ([`refresh-same-limits.txt`](performance-at-scale/refresh-same-limits.txt)):

| | Image, idle | Image, under requests | Static glibc in the same image, under requests |
|---|---|---|---|
| real | 200 MB | 222 MB | 567 MB |
| large, 10,000 | 394 MB | 449 MB | 1,002 MB |
| filled, 50,000 | not run | 1,777 MB | not run |
| large, 50,000 | 1,925 MB | **2,233 MB** | killed at 3 Gi |

With the limit of the manifests, 1 Gi, the service on the large shape at 50,000 **is killed before its first snapshot**: its first ingest alone
peaks at 1,264 MB.

**Report only.** Cold start at 50,000, large: 1.3 s with glibc, 2.4 s with the image. A refresh with the image: 0.7 s on the real catalog,
1.5 s on the large shape at 10,000, 9 s at 50,000. **While requests arrive without pause, a refresh of the image takes five to six times longer**: 4 s, 7 to 9 s, and 46 to
55 s. The analysis in memory with musl and two threads, at 50,000: 1.5 s (large) and 1.7 s (filled), slower than on one ([`phases-musl-50k.txt`](performance-at-scale/phases-musl-50k.txt)). Why: [Unexplained costs](unexplained-costs.md).

## Answer

**No research budget is unmet.** Time is not a constraint at the scale target. Memory is the only resource that grows out of its setting: a service of
50,000 entities needs a limit of **3 Gi** (the worst peak is 2.24 GB without a limit and 2.23 under this one), on stub definitions, where the manifests give 1 Gi, which is right for 10,000. A manifest value meets
that, so Track P has nothing to open.

## Confidence

High for time: budget 1 is met by a factor of 20. Medium for memory. Limits:

- The fixtures hold stub API definitions. A real catalog sends whole OpenAPI documents, so the memory of an ingest and of a refresh is a **lower bound**.
- The 50,000-entity shapes are grown or generated. Nobody has such a catalog here.
- The dense shape at 50,000 has one run per measure.
- The client of the service is Python on the same machine, and its time is in the latencies. Requests without pause are harsher than people.

## Effect on the design

None on the code. R14 and R33 can be closed with the numbers above. The page of the
[manifests](../../reference/kubernetes-manifests.md) could say for which size 1 Gi holds: proposed at the
[gate](../reviews/gate-5.md), not done here.
