---
title: "ADR 0006: Cytoscape.js canvas with dagre"
description: "Confirms brief §4.6, picks the layout."
status: proposed
updated: 2026-12-29
---

# ADR 0006: Cytoscape.js canvas with dagre

## Context

[Visualization study](../studies/visualization.md), software rendering only.

## Decision

Cytoscape.js 3.35.1, canvas renderer, `cytoscape-dagre` layouts. Server-side subgraphs capped at
500 elements with a `truncated` marker. Compound grouping by system is a toggle. The whole
catalog is never drawn; the overview is aggregated.

## Alternatives

| Option | Price |
|---|---|
| Cytoscape + dagre (chosen) | About 160 kB gzip; hub neighborhoods lay out very wide |
| Cytoscape + ELK | 593 kB, 1.5-2.5x slower layout, EPL/GPL license on elkjs |
| Sigma + Graphology | 116 kB, faster for huge flat graphs; no node nesting |
| Backstage `DependencyGraph` | Free and native look; no compound nodes or incremental expansion |
