---
title: Explanation
description: "Why TARGET is built the way it is: the intent, the architecture, the decisions, the evidence and the open risks."
audience: everyone
status: active
updated: 2026-12-31
---

# Explanation

Why TARGET says what it says and is built the way it is. Users need the first two pages; the others are
for those who decide on the project or change it.

- [How to read what TARGET says](reading-the-output.md): what "declared", "upper bound" and "Potential SPOF" promise, and why there is no score
- [Two kinds of evidence](two-kinds-of-evidence.md): what the catalog declares and what a run showed, why they are never merged, and what each reading means
- [The brief](brief.md): the source of intent: product, semantics, decisions, process, acceptance
- [Change brief: experiment proposals](brief-experiment-proposals.md): the source of intent for turning labels and dossiers into reviewable experiment proposals and exporting them as Litmus files; amends brief §2
- [Change brief: tools for agents through MCP](brief-mcp.md): the source of intent for exposing TARGET to AI agents
  as read-only tools through Backstage.
- [Research brief: graph analysis, resilience and chaos experiments](brief-graph-research.md): the source of intent of one
  research task, its hypotheses, budgets and rules for measuring. No production change
- [Research brief: from dependencies to product impact](brief-impact-research.md): the source of intent of three linked
  studies, on what an outage would expose and for which products. No production change
- [Architecture](architecture.md): boundaries, components, schema, projections, metric catalogue, API contract, security, deployment, the documents of a proposal
- [Risk register](risks.md): the open risks
- [Decisions](decisions/index.md): one record per decision, with the alternatives priced
- [Studies](studies/index.md): research and measurements, the [performance baseline](studies/performance-baseline.md) among them
- [Gate reviews](reviews/index.md): the packets of the review gates and the independent review of the MVP

The brief is the source of intent. Its text is as the operator wrote it; only the paths it
names follow this layout. When evidence contradicts it, its §12.4 applies: write the conflict
up as a draft ADR with a recommendation, and raise it at the next gate.
