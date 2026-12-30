---
title: "Spike 5: graph visualization"
description: Cytoscape.js, Sigma.js and Backstage's DependencyGraph measured on a seeded 10k-node, 40k-edge graph.
audience: contributors
status: complete
updated: 2026-12-29
---

# Visualization

## Question

Cytoscape.js, Sigma.js with Graphology, or Backstage's own graph components: how do they behave
on a 500-element neighborhood and on the whole 10k catalog, with layered layouts and compound
nodes, and what do they cost in bundle size, license and compatibility?

## Method

`spikes/visualization/`: `gen.js` builds a seeded graph (10,000 nodes, 40,000 edges, 200 systems,
positions precomputed). `run.js` bundles `bench.js` with esbuild and drives Chromium
159.0.8154.112 through Playwright 1.63.0 at 1280x800. The neighborhood is a BFS from the highest-degree
node until nodes plus edges reach 500 (238 nodes, 262 edges); "1500" is 662 and 838.

**Rendering was headless and in software (SwiftShader).** Absolute frame times do not predict a
user's machine, and WebGL is penalized most, because the GPU work runs on the CPU. Use the numbers
for orders of magnitude and for layout cost, which is plain JavaScript.

## Evidence

Run by me, milliseconds. "Pan" is the median frame interval over 30 pans (17 = 60 Hz cap).
"Restyle" is recolouring 20 edges, as path highlighting would.

| Scenario | First render | Pan | Restyle |
|---|---|---|---|
| Cytoscape canvas, 500 | 225 | 17 | 34 |
| Cytoscape WebGL, 500 | 382 | 17 | 43 |
| Sigma, 500 | 390 | 17 | 37 |
| Cytoscape canvas, 500, 136 compound parents | 251 | 17 | 36 |
| Cytoscape WebGL, 500, compound | 616 | 50 | 62 |
| Cytoscape canvas, 10k/40k | 5,600-6,200 | 17 | 640 |
| Cytoscape canvas, 10k/40k, 200 parents | 9,000-13,000 | 17 | 800 |
| Cytoscape WebGL, 10k/40k | 7,000 | 700 | 910 |
| Sigma, 10k/40k | 1,400 | 800 | 900 |

Canvas panning at 60 Hz on the whole graph is probably Cytoscape reusing cached layer textures;
I did not confirm the mechanism. All whole-graph pictures were an unreadable grey mass.

| Layout (on top of render) | 500 | 500 compound | 1500 |
|---|---|---|---|
| dagre (`cytoscape-dagre`) | 150 | 500 | 450 |
| ELK layered (`cytoscape-elk`) | 340 | 740 | 960 |

Layout of the whole graph was not attempted. A hub neighborhood lays out as one very wide layer
under both Cytoscape's ELK and Backstage's dagre: readable only when zoomed.

Backstage `DependencyGraph` (`@backstage/core-components` 0.18.17, dagre 1.x, SVG with one React
subtree per element), in the plugin dev app: visible in about 360 ms at 500 (1,219 DOM elements)
and 940 ms at 1500 (3,491), including app start after sign-in, so not comparable with the table above.
Zoom stayed at 17 ms.

| Package (run: npm, esbuild minified) | Version | License | gzip |
|---|---|---|---|
| cytoscape | 3.35.1 | MIT | 144 kB |
| + cytoscape-dagre (@dagrejs/dagre) | 4.1.0 (3.1.5) | MIT | 160 kB |
| + cytoscape-elk (elkjs) | 2.4.0 (0.12.2) | MIT (elkjs: EPL-2.0 OR GPL-3.0-or-later) | 593 kB |
| sigma + graphology | 4.1.4, 0.26.0 | MIT | 116 kB |
| @react-sigma/core (not measured) | 6.0.0 | MIT | peers: React 18 or 19, sigma 4 |

The pinned Backstage 1.58.0 app resolves React 18.3.1. Cytoscape and Sigma do not depend on React.
`react-cytoscapejs` 2.0.0 (peer `react >=15`) exists; I did not try it. A `useEffect` that creates
the instance on a ref and destroys it on unmount is enough. I did not run Cytoscape inside a
Backstage page.

## Answer

- **Keep Cytoscape.js, canvas renderer.** At the viewport size the product uses (a few hundred
  elements) every candidate is fast; Cytoscape has compound nodes built in and layered layouts as extensions.
  Do not enable its experimental WebGL mode: no gain seen here, though software GL cannot settle it.
- **Lay out with dagre, not ELK.** It is 1.5 to 2.5 times faster here, 430 kB (gzip) smaller and
  avoids elkjs's license. Revisit if nesting quality is poor: I compared timings, not quality
  systematically.
- **Never render the whole catalog.** 5 to 13 s to first render and no readable picture. The
  overview must be aggregated by system and domain, as `/api/v1/graph/overview` already proposes.
- **Sigma is not needed.** Its advantage is large flat graphs (4x faster first render); Graphology
  has no node nesting, so grouping would be hand-built.
- **Do not reuse `DependencyGraph` for the explorer.** It is adequate for small directed graphs and
  matches Backstage's look, but it has no compound nodes and no element-level API for expansion or
  path highlighting beyond custom render functions (read from source). It costs no extra
  dependency, so it remains a reasonable choice for a small graph inside a dossier.

## Confidence

High for bundle sizes, licenses, layout cost order and "do not draw 10k". Medium for the
Cytoscape choice on performance: software rendering, a synthetic graph with random cross-system
edges, and no interaction testing by a person.

## Effect on the design

- Brief §4.6 is confirmed. No Sigma fallback is justified by these measurements.
- The neighborhood API should cap elements (500 is comfortable) and report truncation, and should
  let the client limit fan-in expansion: hubs, which TARGET exists to show, give the worst layouts.
- Compound grouping by system should be a toggle: it multiplies layout time by 2 to 3.5 and adds many
  one-node boxes when neighbors come from many systems.
