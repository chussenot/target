---
title: Studies
description: The research spikes of brief §13 and the measurements, each with its question, method, evidence and answer.
audience: contributors
status: active
updated: 2027-01-01
---

# Studies

Research and measured evidence ([brief](../brief.md) §13 and §14). A study is a record of what
was found when it was written: the decisions taken from it are the [ADRs](../decisions/index.md).

| Study | What it holds |
|---|---|
| [API definition parsing](api-definition-parsing.md) | Spike 4 of brief §13. Lenient operation extraction, parser choice, limits, parse statuses, raw definition retention. |
| [Backstage plugin](backstage-plugin.md) | Frontend plugin conventions on Backstage 1.58.0, the proxy path proved end to end, and what Catalog Graph already does. |
| [Spike 1: Catalog API](catalog-api.md) | Pagination, fields, relations, refs, definitions, payload size, limits, token restriction and filtered responses of the catalog API on Backstage 1.58.0. |
| [Graph engine](graph-engine.md) | Spike 3 of brief §13. Which petgraph and rustworkx-core functions compute each §6 metric, their traps, determinism and timings. |
| [Performance baseline](performance-baseline.md) | Wall time, peak memory and HTTP latency of every command and of the service at 10,000 entities, on a catalog-shaped graph and on a dense one with a large cycle, before and after the two optimisations made while recording it, against the one budget the design states; and the binary of the container image, about twice as slow, an open decision. |
| [Prior art](prior-art.md) | Metric definitions worth reusing, known pitfalls, what users found hard to use, and effects on TARGET §6-§7. |
| [Spike 2: Relation semantics](relation-semantics.md) | Relation types, pair completeness, dangling and multi-provider relations, subcomponentOf and relation density on Backstage 1.58.0. |
| [Visualization](visualization.md) | Cytoscape.js, Sigma.js and Backstage's DependencyGraph measured on a seeded 10k-node, 40k-edge graph. |
| [Litmus operator mode](litmus-operator-mode.md) | Research for the experiment-proposals change, questions 1, 2, 8 and 9. The Litmus version to pin, how strict its CRDs are, what a ChaosEngine needs without ChaosCenter, the permissions of pod deletion, and what ChaosCenter would change. |
| [Spike: Litmus pod deletion semantics](litmus-pod-delete-semantics.md) | What a ChaosEngine, the pod-delete fault, an inline HTTP probe and a ChaosResult do on Litmus 3.33.0, read from source and run on kind. |
| [Litmus confirmations](litmus-confirmations.md) | Task 3.3 of the experiment-proposals change: the probe pair as exported, a failure before the first deletion, tunables, verdicts, the disruption budget and the reduced permissions, run on Litmus 3.33.0 with every output kept. |
| [Proposal contract mechanics](proposal-contract-mechanics.md) | Questions 10 to 12 of the change brief §13 and the sharing of canonical JSON (§5.1): writing YAML with serde-saphyr 3.2.0, generating the JSON Schema, enforcing the crate dependency rule in check. |
| [Workload hints and downloads](workload-hints-and-downloads.md) | What the Kubernetes annotations mean on Backstage 1.58.0 and the rule that reads them, what a snapshot keeps of them in `raw`, and how a package is downloaded through the proxy over GET. |
| [Actions Registry and MCP](actions-registry-and-mcp.md) | Phase 1 of the agent-tools change: how Backstage 1.58.0 registers actions, serves them over MCP and authorizes the caller, and how large the answers of TARGET are for an agent. |
| [Performance at scale](performance-at-scale.md) | Study 1 of the [research brief](../brief-graph-research.md). Time and memory on the real shape and at 50,000 entities, against the research budgets: none is unmet, and the service needs 3 Gi there. |
| [Unexplained costs](unexplained-costs.md) | Study 2. The measured causes of R26, R31 and R32, and the price of each remedy. |
| [Graph algorithms](graph-algorithms.md) | Study 3. Why no published technique is worth a prototype. |
| [Label stability](label-stability.md) | Study 4. How far each label is from its threshold, and the seven in ten "Potential SPOF" that rest on one declared relation. |
| [Indicators and time](indicators-and-time.md) | Study 5. No new structural indicator passes, and what misleads a comparison over time. |
| [Choosing an experiment](choosing-an-experiment.md) | Study 6. What the drafts of the real catalog are, and what should stop one. |
| [Reading an experiment](reading-an-experiment.md) | Study 7. The one fact a person could add to a result, and the load. |
| [Declared and observed](declared-and-observed.md) | Study 8, on paper. What traces could say of the catalog, and the count that would settle it. |
| [What a dependency means](what-a-dependency-means.md) | Study 1 of the [impact research brief](../brief-impact-research.md). Which declared dependencies would carry an outage, read from the roles of their two ends, and the four answers that settle most of the rest. |
| [What an outage exposes](what-an-outage-exposes.md) | Study 2. The exposure under each reading, why the first rows of the list are not about outages, and the cheapest remedy. |
| [Products and capabilities](products-and-capabilities.md) | Study 3. The exposure by the two levels of domains, and what TARGET cannot place and does not say. |
| [Where it can break](where-it-can-break.md) | What can be predicted from the declared graph alone, how far a prediction holds, and the ten faults that would test most of them. |

The raw runs of the performance baseline are committed beside its page, in
`performance-baseline/`: [`bench.txt`](performance-baseline/bench.txt) is the recorded run,
which `mise run demo` reads; [`before.txt`](performance-baseline/before.txt) and
[`before-closures.txt`](performance-baseline/before-closures.txt) are the two earlier runs the
page compares it with.
