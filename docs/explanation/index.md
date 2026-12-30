---
title: Explanation
description: "Why TARGET is built the way it is: the intent, the architecture, the decisions, the evidence and the open risks."
audience: contributors, maintainers
status: active
updated: 2026-12-30
---

# Explanation

- [How to read what TARGET says](reading-the-output.md): declared, upper bound, Potential SPOF, no score
- [The brief](brief.md): the source of intent: product, semantics, decisions, process, acceptance
- [Architecture](architecture.md): components, schema, projections, metric catalogue, API contract, security, deployment
- [Risk register](risks.md): the open risks
- [Decisions](decisions/index.md): one record per decision, with the alternatives priced
- [Studies](studies/index.md): research and measurements, the [performance baseline](studies/performance-baseline.md) among them
- [Gate reviews](reviews/index.md): the packets of the review gates and the independent review of the MVP

The brief is the source of intent. Its text is as the operator wrote it; only the paths it
names follow this layout. When evidence contradicts it, its §12.4 applies: write the conflict
up as a draft ADR with a recommendation, and raise it at the next gate.
