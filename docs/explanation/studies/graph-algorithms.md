---
title: "Graph algorithms"
description: "Study 3 of the graph research brief: no published technique of §5.1 passes the closing rule, and Track P closes without a prototype."
audience: contributors
status: complete
updated: 2027-01-01
---

# Graph algorithms

## Question

Does any technique of the [research brief](../brief-graph-research.md) §5.1 pass the closing rule of §1.1?

## Method

The five numbers of §1.1 come from [Performance at scale](performance-at-scale.md). The statements of the papers were checked in their full text on 2027-01-01,
in the version given. Nothing was prototyped.

## Evidence

**The five numbers**, on the worst shape that binds, one thread (E4): the filled real shape at 50,000 entities for time, `generated-large` for memory:

| | H1, H2: betweenness | H5: the whole analysis | H4: reachability |
|---|---|---|---|
| 1. The phase | 561 ms | 1,114 ms | 128 MB more at the peak |
| 2. Its share | 25 percent of `target targets` | 49 percent | 6 percent of the 2.24 GB of a refresh, per analysis held |
| 3. The most it could save | 561 ms | 1,114 ms | about 0.4 GB for the three a refresh can hold |
| 4. The budget unmet | none | none | none |
| 5. The least that would meet it | nothing to meet | nothing to meet | nothing to meet |

On the real catalog numbers 1 are 3.9 ms, 24.4 ms and about 1 MB. Number 4 closes every candidate.

**What the papers say**

| Paper | Statement that carries the verdict | Level |
|---|---|---|
| [1209.6007v1](https://arxiv.org/abs/1209.6007) | "we are interested in unweighted undirected networks" (§1); for directed ones, "a complete modification may be required" for some techniques (§5), though §1 says the splitting ones remain valid. 59 percent less time on average over 21 graphs, of which node ordering about 20 (§4.1, §4.2) | E2 |
| [1406.4173v2](https://arxiv.org/abs/1406.4173) | the partition is an input (§5); 200 random targets, in Python (§7); for all nodes the main step grows by the square of the number of parts (§6), with no experiment | E2 |
| [1604.08553v4](https://arxiv.org/abs/1604.08553), [2106.03462v2](https://arxiv.org/abs/2106.03462) | an absolute error on the value normalized by n(n − 1) (Algorithm 1 and Theorem 2; Theorem 4.6). The top-k variant of the second gives a relative error (Definition 4.11) | E1 |
| [1708.08739v3](https://arxiv.org/abs/1708.08739) | at an error of 0.01 the sampling drew 15,036 to 19,908 paths and returned 0 for all 40 nodes (Table 3) | E2 |
| [1311.2147v3](https://arxiv.org/abs/1311.2147) | only a weight that decreases or a new edge (§1); distances and counts for every pair, one graph per source (Algorithm 3) | E1 |
| [1510.07971v1](https://arxiv.org/abs/1510.07971) | covers deletions (§1, §5.7), but approximates, with the absolute error above | E1 |
| [1506.05783v3](https://arxiv.org/abs/1506.05783) | exact, covers deletions; "all known dynamic algorithms require at least Ω(n²) space"; no experiment | E1 |
| [2311.12314v1](https://arxiv.org/abs/2311.12314) | an experiment on 14 graphs (abstract). Removing edges changes the exact answer | E2 |

**The arithmetic of H2.** On 6,271 nodes one unit before normalization is 1 / 39.3 million = 2.5 × 10⁻⁸. An error of 0.01 is 393,000 units; the largest real
value is 5,246 and the label is decided at 5. Whatever the bound used, a path drawn at random crosses a node of value 5 once in 7.9 million draws, and the
**largest** node once in 7,500. The exact computation is 6,271 traversals. That also closes the top-k variant, whose error is relative: it cannot rank what it has not seen.

## Answer

**No. Track P closes, without a prototype.**

| | Verdict | Why |
|---|---|---|
| H1, exact headroom | **rejected** as worth taking | no budget is unmet; 3.9 ms on the real catalog (E4). Headroom exists on the dense shape: [Unexplained costs](unexplained-costs.md), R31 |
| H2, sampling | **rejected** (E5) | it needs more traversals than the exact computation |
| H4, less memory for reachability | **rejected** | bit rows are at most a fifth of the peak. A limit in the manifest does what is needed (E4) |
| H5, incremental | **rejected** (E5) | the analysis of a real snapshot takes 24 ms in a refresh of 0.7 s. The exact methods need memory for every pair of nodes |

## Confidence

High: the verdicts rest on a measured share, not on the quality of a paper. They hold for the shapes measured. A real catalog with a large cycle, as the dense shape has, would
reopen H1 first, with the direction of the second pass.

Three statements of the brief do not hold as written, and none changes a verdict. §5.1 gives 13,618 as the lowest number of samples with a value of 0: that figure is of another table,
run on the highest node. The two dynamic methods cover deletions; only 1311.2147 does not. A graph of fewer edges than nodes can still have a cycle, so "nothing to remove" is too strong.

## Effect on the design

None. Betweenness stays exact, and is recomputed whole.
