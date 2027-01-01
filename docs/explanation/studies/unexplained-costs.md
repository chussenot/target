---
title: "Unexplained costs"
description: "Study 2 of the graph research brief: the measured causes of R26 (the image binary), R31 (betweenness slower than its spike) and R32 (what-if on one thread)."
audience: contributors
status: complete
updated: 2027-01-01
---

# Unexplained costs

## Question

What causes R26, R31 and R32 of the [register](../risks.md)?

## Method

The machine, the commit, the shapes and `run.sh` are those of [Performance at scale](performance-at-scale.md). The programs are in `spikes/graph-research/`:

- **R31**: `gr brandes` times TARGET and the unchanged code of the [graph engine study](graph-engine.md) on one graph;
  `gr variants` changes one difference at a time.
- **R26**: one program built four ways, glibc or musl, with the allocator of the system or mimalloc 0.1.48, plus the binary of the image, plus
  a static glibc build (`+crt-static`). `perf` profiles the first four.
- **R32**: a what-if with betweenness on one thread, on four, and without it.

## Evidence

All of it measured on TARGET (E4).

### R31: the second pass walks the longer way

On the dense graph, one thread ([`r31.txt`](unexplained-costs/r31.txt)): TARGET 1,489 to 1,506 ms, the study 926 to 936 ms. The same factor, 1.6,
on the study's own graph. Of the 2.2 the risk reports, 1.6 is the code; the rest, 1.4, is the machine, since the two numbers were
recorded on two.

Brandes adds the dependencies up in a second pass over the nodes reached. TARGET walks the **incoming** edges of each, and discards
those whose source was not reached; the study walks the outgoing ones. On this graph that is 215.5 million edges read against 67.0 million
([`r31-variants.txt`](unexplained-costs/r31-variants.txt)):

| Variant, one thread | Time |
|---|---|
| incoming, 64-bit indices (TARGET's way) | 1,427 to 1,457 ms |
| incoming, 32-bit indices | 1,340 to 1,355 ms |
| outgoing, 64-bit | 943 to 946 ms |
| outgoing, 32-bit | 922 to 929 ms |

The direction explains the gap, and the width of the index little. Walking the other way changes the order of the additions, so it can change the last
digits, and the bytes between versions. Not measured: every variant, TARGET's direction included, differs from TARGET in 3 values, because TARGET adds by chunks.

The most a fix could bring: about 560 ms on the dense shape at 10,000. **On the real catalog the whole betweenness takes 3.9 ms.**

### R26: `memcpy` first, the allocator second

`target targets` on the large shape, 10,000 entities ([`r26-commands.txt`](unexplained-costs/r26-commands.txt),
[`commands-image.txt`](performance-at-scale/commands-image.txt)). All the binaries write the same bytes.

| Binary | 1 thread | 4 threads | Peak memory, 4 threads |
|---|---|---|---|
| image (musl) | 639 ms | 720 ms | 108 MB |
| musl, built here | 652 ms | 720 ms | 109 MB |
| musl, mimalloc | 523 ms | 481 ms | 220 MB |
| glibc | 353 ms | 324 ms | 149 MB |
| glibc, mimalloc | 292 ms | 252 ms | 223 MB |
| static glibc | 320 ms | 290 ms | 148 MB |

- **One thread.** `memcpy` of musl takes 36 percent of the run, and `memcmp` 8; glibc spends 7 and 4 percent there, of a run half as long
  ([`r26-perf.txt`](unexplained-costs/r26-perf.txt)). Changing the allocator alone recovers 130 ms of the 300.
- **Several threads.** The allocator of musl takes one lock. In memory, the analysis goes from 173 ms on one thread to 244 on four; with mimalloc, from 116 to 80
  ([`r26-phases.txt`](unexplained-costs/r26-phases.txt)).
- **The service.** Under the same two CPUs and 1 Gi, a refresh under requests takes 7.3 to 8.5 s with musl and 1.2 to 1.4 s with static glibc
  ([`refresh-same-limits.txt`](performance-at-scale/refresh-same-limits.txt)). That the lock is the cause is by argument: the run was not profiled.

Remedies, priced:

| Remedy | Gives | Costs |
|---|---|---|
| static glibc, one build flag | the time of glibc; still an empty image. Names resolve in it ([`static-glibc-dns.txt`](unexplained-costs/static-glibc-dns.txt)) | **memory doubles under requests**: 1,002 MB at 10,000 entities against 449, for a limit of 1,049. At 50,000 it is killed at 3 Gi, where musl peaks at 2,233 |
| the same with `MALLOC_ARENA_MAX=2` | a refresh of 1.4 to 3.2 s | 716 MB at 10,000, 2,750 MB at 50,000 |
| glibc on a base image | the same | the same, and a base image to keep patched |
| mimalloc on musl | a fifth to a third | a dependency, twice the memory on a command, `memcpy` unchanged |

### R32: the cost is real and small

Shortest of three runs, in memory ([`phases.txt`](performance-at-scale/phases.txt), [`phases-dense.txt`](performance-at-scale/phases-dense.txt)):

| What-if | without betweenness | on 1 thread | on 4 threads |
|---|---|---|---|
| real | 15.6 ms | 19.0 ms | 15.5 ms |
| real, 50,000, filled | 487 ms | 1,027 ms | 560 ms |
| large, 50,000 | 548 ms | 938 ms | 511 ms |
| dense, 10,000 | 80 ms | 1,547 ms | 464 ms |
| dense, 50,000, one run | 857 ms | 63,747 ms | 22,061 ms |

One thread costs a request 3 ms on the real catalog and about half a second at the scale target. Only the dense shape makes it
long, and the request has to ask for it.

## Answer

- **R26**: the C library of the image. Its `memcpy` explains most of the gap on one thread, and the single lock of its allocator why more threads do not help.
- **R31**: 1.6 of the 2.2 is the direction of the second pass of Brandes, the rest is the machine.
- **R32**: as stated, by design, and it costs milliseconds on the real shape.

None has a budget behind it, and [Performance at scale](performance-at-scale.md) finds none unmet.

## Confidence

High for R31, where one line reproduces the whole difference, and for R26 on one thread. Medium for the service under requests. Its arenas are a part of the
memory of glibc, as the variable shows. The static build was tried with the resolver of Docker, not in a pod.

## Effect on the design

The register said the cause of R26 was probably the allocator: that is half of it. The fix that looks free, another C library, would take the service to within 5 percent of its memory limit.
It is a trade for the operator, at the [gate](../reviews/gate-5.md).
