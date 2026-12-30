---
title: "Spike 7: prior art on dependency-graph risk analysis"
description: Metric definitions worth reusing, known pitfalls, what users found hard to use, and effects on TARGET §6-§7.
audience: contributors
status: complete
updated: 2026-12-29
---

# Prior art

## Question

What do existing tools and papers say about finding structurally risky services in a dependency graph: which definitions to reuse, which pitfalls to avoid, and what users found useless?

## Method

Web search and page fetches on 2026-12-29. No code was run and no tool was installed. Fetched pages were read through an extraction tool that summarizes, so figures below were not checked line by line, except Treynor et al., whose PDF text was read directly. "Snippet" means seen only as a search result, not fetched. The search was short, not a literature review.

## Evidence

| Id | Source | Read | What it supports |
|---|---|---|---|
| E1 | Treynor et al., [The Calculus of Service Availability](https://static.googleusercontent.com/media/sre.google/en//static/pdf/calculus_of.pdf), ACM Queue 2017 | PDF text | A *critical* dependency is one whose malfunction causes a corresponding malfunction. A shared one is counted once, however often and deep it appears. Mitigations: capacity cache, failing open, graceful degradation |
| E2 | Google, [SLOs for services with dependencies](https://cloud.google.com/blog/products/devops-sre/defining-slos-for-services-with-dependencies-cre-life-lessons) | page | Hard, soft and in-between dependencies; also "structurally implicit" ones (zone, region, DNS, service discovery) |
| E3 | Bakhtin et al., [Network methods for hub-like microservice detection](https://arxiv.org/html/2506.07683), arXiv 2506.07683v2 | page | Static graphs of 25 open-source Java projects, 251 services |
| E4 | [Complexity at Scale: an Alibaba deployment](https://arxiv.org/html/2504.13141v3), arXiv 2504.13141v3 | first 100k of 148k characters | Trace-derived graph aggregated over 14 days versus 1-minute snapshots |
| E5 | Yang et al., [AID: dependency intensity](https://arxiv.org/abs/2109.04893), arXiv 2109.04893 | abstract | Knowing that A calls B does not say how much B affects A; they measure it from traces |
| E6 | [Blast-radius prediction demo](https://github.com/apharnakamathr/microservice-dependency-and-blast-radius-prediction), unreviewed, 18-service mesh | README | A planted single point of failure was a leaf, so not an articulation point, yet had about 5x the measured blast radius of peers (method thinly documented) |
| E7 | [Backstage plugin directory](https://backstage.io/plugins) | page | No listing seen offers dependency ranking, cycle or blast-radius analysis |
| E8 | [Catalog Graph README](https://github.com/backstage/backstage/blob/master/plugins/catalog-graph/README.md), `master` | page | Entity card, explorer page and graph component with relation filters; no analysis described |
| E9 | [community-plugins #12074](https://github.com/backstage/community-plugins/issues/12074), opened 2026-11-16, open | page | Proposes mirroring the catalog to Spanner Graph, including blast-radius queries |
| E10 | Ghoniem, Fekete, Castagliola, InfoVis 2004 | snippet; fetches were blocked | Above about 20 vertices, matrices beat node-link on most tasks; path finding is the exception |
| E11 | C. Sridharan, [Distributed tracing: we've been doing it wrong](https://copyconstruct.medium.com/distributed-tracing-weve-been-doing-it-wrong-39fc92a857df) | snippet; fetch returned 403 | A whole-system topology view helps little when one service is in trouble; centre the view on that service |

## Answer

### Definitions worth reusing

- **Critical dependency** (E1) and **hard / soft / degraded** (E2). The catalog cannot express these, so they belong in vocabulary, unknowns and questions, not in computed edge attributes.
- **Blast radius as a set**: each dependent counted once regardless of path count or depth. This is consistent with E1 and with §6.
- **Dependency intensity** (E5): a name for what a future runtime source would add to an edge.

No source I read validates a structural metric on *declared* catalog data against real incident impact.

### Pitfalls

1. **Hub detectors disagree and over-flag** (E3). Agreement across all methods was Fleiss' kappa 0.03. Three degree-threshold variants flagged 66 to 119 of 251 services, with precision 0.14 to 0.73 depending on method and on how infrastructure hubs were counted. The betweenness-with-clustering and hub-score selections had zero precision *as hub detectors*; this was not an impact measurement.
2. **Platform services dominate** (E3). Of 95 true or infrastructural hubs, 51 were infrastructural (registries, brokers): central by design, known already. The authors advise removing or allow-listing them.
3. **Connectivity structure is not impact** (E6, weak). A heavily required node is not an articulation point when its callers are also connected by other paths.
4. **A graph without time overstates** (E4). A service ranked 26th by aggregate in-degree ranked 4,809th by average in-degree at an instant. Both graphs there are observed, not declared, so this shows only that "has ever depended" differs from "depends now". I found **no measurement of declared-versus-runtime drift**.
5. **Implicit dependencies are missing** (E2): no descriptor lists DNS or a zone unless someone models it.

### What users found useless

Evidence is thin. E10 and E11 (both snippets) argue against a whole-graph node-link view as the main tool. I found **no source** showing that users rejected opaque risk scores; the case for §7.2 rests on reasoning (traceability, and E3's disagreement between methods), not on user research. No claim from memory is used in this study.

## Confidence

- High: E1 and E2 definitions.
- Medium: E3 figures (small open-source systems, author-labelled ground truth) and the gap in Backstage (E7, E8: absence in what was read, not proof; private plugins are invisible).
- Low: E6, E10, E11.

## Effect on the design

Nothing found contradicts the brief. §3.3, §6 naming rules and §7.2 (no opaque score) hold. Recommended refinements:

| § | Change |
|---|---|
| 6 | Do not add PageRank or a composite centrality. No evidence here that either predicts impact from a static graph. |
| 6 | Never word betweenness or articulation points as impact. Add a fixture where a shared database has a large blast radius but is **not** an articulation point. |
| 7.1 | Treat thresholds as unvalidated: configurable, printed in each label's evidence with rank and population size. Coverage or `targets` should report how many entities carry each label, so over-flagging on the real catalog is visible. Fixtures prove the rule runs, not that it is useful. |
| 7.1 | Let the operator mark platform entities (configured refs, types or tags). Show them as such and allow filtering; never drop them silently or change their metrics. |
| 7.3 Questions | Add templates for mitigation: "Do the consumers of `<x>` fail open, serve cached data or degrade? Which treat it as optional?" |
| 7.3 Unknowns | Add "implicit infrastructure dependencies absent from the catalog" and "whether this declared dependency is still exercised". |
| 4.6, 4.7 | Keep the table as the entry point and the explorer target-centred, with path highlighting. Cap default expansion well below the 500-element test size and aggregate beyond it (to be settled by spike 5). |
| 10 | TARGET's addition over Catalog Graph: ranking with evidence, transitive impact, cycles, dossiers. Check #12074 again at Gate 1; it overlaps on blast-radius queries but needs Cloud Spanner. |
