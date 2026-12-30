---
title: "ADR 0006: Cytoscape.js canvas with dagre"
description: "Confirms brief §4.6, picks the layout."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0006: Cytoscape.js canvas with dagre

## Context

[Visualization study](../studies/visualization.md), software rendering only.

## Decision

Cytoscape.js 3.35.1, canvas renderer, `cytoscape-dagre` layouts. Server-side subgraphs capped at
500 elements with a `truncated` marker. Systems and domains render as compound nodes, as §4.6
asks; a toggle switches grouping off, because it multiplies layout time by 2 to 3.5. The whole
catalog is never drawn; the overview is aggregated.

**Verified in Slice 4 (`tgt-4.1`):** Cytoscape.js 3.35.1 with `cytoscape-dagre` 4.1.0 draws
inside a page of the Backstage 1.58.0 test application, loaded on demand in a chunk of its own,
one instance owned by the component and destroyed with it. Nothing conflicted with React.

## Alternatives

| Option | Price |
|---|---|
| Cytoscape + dagre (chosen) | About 160 kB gzip; hub neighborhoods lay out very wide |
| Cytoscape + ELK | 593 kB, 1.5-2.5x slower layout, EPL/GPL license on elkjs |
| Sigma + Graphology | 116 kB, faster for huge flat graphs; no node nesting |
| Backstage `DependencyGraph` | Free and native look; no compound nodes or incremental expansion |
