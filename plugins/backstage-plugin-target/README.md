---
title: backstage-plugin-target
description: The Backstage frontend plugin of TARGET, its layout, how it reaches the API through the proxy, and how to work on it.
status: active
updated: 2026-12-30
---

# backstage-plugin-target

`@internal/backstage-plugin-target` shows what `target serve` computes inside Backstage: a
frontend plugin on the new frontend system, for the Backstage release pinned in
`backstage/backstage.json`. It has no backend of its own. The requirements are the spec
`topology-visualization`; the decisions are ADR 0003, 0006, 0007 and 0008.

## What it adds to an application

| Extension | Is |
|---|---|
| `page:target` | the one page, at `/target`, and so the one navigation entry, titled TARGET |
| `sub-page:target/targets` | the Targets view, at `/target/targets`: the page opens it first |
| `sub-page:target/explorer` | the Topology Explorer, at `/target/explorer?ref=<entity ref>` |
| `api:target` | the client of the TARGET API |

An application with `app.packages: all` installs it by naming the package in its
dependencies, as `backstage/packages/app` does. It needs the proxy endpoint of brief §4.3:

```yaml
proxy:
  endpoints:
    '/target':
      target: http://target.<namespace>.svc:8080
      credentials: require
      allowedMethods: ['GET']
      headers:
        Authorization: Bearer ${TARGET_API_TOKEN}
```

The token lives in the environment of the Backstage backend. The plugin never holds it: it
asks the discovery API for the proxy base URL, sends `GET` requests through the fetch API,
which adds the user's Backstage credentials, and the proxy adds the token on the server.

## Layout

| Path | Holds |
|---|---|
| `src/plugin.tsx`, `src/routes.ts` | the extensions and the route refs; the address of the explorer |
| `src/api/generated/openapi.ts` | the types of every API document, generated: never edited |
| `src/api/types.ts` | names for those types. No shape is written by hand |
| `src/api/TargetApi.ts`, `TargetClient.ts` | the API as the views use it, and its one implementation |
| `src/api/TargetApiError.ts` | a refusal read from its problem document (RFC 9457) and sorted into what a view does about it |
| `src/hooks/` | `useRequest`: a request that is loading, ready or failed, with its retry |
| `src/components/` | what both views share: the snapshot banner, the loading and error states, the text of an entity and of a number, the Cytoscape canvas |
| `src/views/<View>/` | one directory per view, with its tests beside it |
| `src/views/TargetsView/` | `useTargetsList` (order, facets, pages, one snapshot), `facets.ts`, `columns.tsx`, `TargetsFacets.tsx`, and `TargetsView.tsx` that only lays them out |
| `src/views/TargetsView/DossierPanel/` | the dossier of the target selected in the table (`?ref=` of the Targets address), on the snapshot of the table: `useDossier`, `dossierText.ts` (the words and the caps of every list), `parts.tsx`, `sections.tsx`, `DossierPanel.tsx` |
| `src/views/TargetsView/WhatIf/` | the what-if of the selected target: `removals.ts` (at most 50, refused here before any request), `useWhatIf`, `WhatIfSection.tsx` (before and after; says that nothing was modified) |
| `src/views/TargetsView/Experiments/` | the experiments of the selected target, last in the dossier panel: `ExperimentsSection.tsx` (the draft, the refusal, a service without the route), `DraftProposal.tsx` (each fact with its source, the suggestions apart, what blocks an export), `DraftYaml.tsx` and `YamlToCopy.tsx` (the YAML to copy), `StoredProposals.tsx` (the list, and the files that gave no proposal), `StoredProposal.tsx` (one, with its three facts), `LitmusPackage.tsx` (the files of a package as text, or the refusal), `saveFile.ts` (a text saved from the browser), `ProposalResults.tsx` (one block for each result), `draftText.ts` and `storedText.ts` (the words), `parts.tsx`; `controls.test.tsx` lists every control |
| `src/components/GraphCanvas/` | the Cytoscape canvas: `elements.ts` (the elements of an API answer, the boxes of systems and domains), `layout.ts` (a wide layer of dagre folded into rows), `GraphCanvas.tsx` (one instance, the stylesheet, decorations that change no layout, the tap on a node) |
| `src/views/ExplorerView/` | the Topology Explorer: `useExplorer` (every request of the canvas and the pinned snapshot: neighbourhood, expansion, path; `useEntitySearch`), `canvas.ts` (the union of the answers, what they left out, the two sides of the selected entity), `decorations.ts`, `explorerText.ts` (the words and the legend), the parts (`EntitySearch`, `ExplorerControls`, `Legend`, `NodeDetails`, `PathSection`, `NeighborhoodText`, `Overview`) and `ExplorerView.tsx` that only lays them out |
| `src/documentation.ts` | the one outside address of the plugin: the how-to a draft links to, never requested |
| `src/wording.ts`, `src/wording.test.ts` | the fixed words, and the search of every source file for the forbidden ones |
| `src/__testUtils__/` | the test support (`api.ts`, `fakeCytoscape.ts`: what a view hands to the canvas, without a canvas) and `recorded/`, answers of `target serve` on fixtures |

Rules every view follows:

- It shows the `SnapshotBanner` of the answer it is computed from, and sends that snapshot id
  with every later request.
- It shows `LoadingState` while it waits and `ProblemState` when a request fails, in place of
  the data and never beside it. A `stale` error (410, or 404 for the snapshot) starts the
  view again on the current snapshot.
- It asks the API for every order, filter and page, and shows rows where the API put them:
  nothing is ranked, filtered or counted in the browser.
- Text of the API is rendered as React text. No file turns a string into markup.
- A refusal to draft a proposal is an answer: it is shown with its reason, never as an error.
  Nothing in the experiments section is a field to fill in: a draft is completed in a file.
- A label, a proposal, a package and a result are four blocks, each named by its heading. The
  completeness, the origin and the results of a stored proposal are three facts in words, and a
  reading never stands beside a label.
- A file is saved from the text the page already read through the fetch API. No link points at
  the service. A new control of the experiments section fails `controls.test.tsx` until it is
  named there with what it does, and none may write, start or record anything.
- A canvas is never the only carrier: the explorer lists the same entities and declared
  dependency edges as text, where the name of an entity selects it as a tap on its node
  does. A kind is a shape, a side is a line style, and every edge says "requires".
- "Potential SPOF", "upper bound over declared dependencies" beside every blast radius,
  "declared" for what the catalog says. The wording test searches for the words that must
  not appear.

## Working on it

```bash
mise run backstage      # install, this plugin's gates, then the test application
mise run plugin         # this plugin only: generated types, types, lint, tests
mise run plugin-types   # write src/api/generated/openapi.ts again
```

- **Types.** `openapi/target.openapi.json` is the contract. After `mise run openapi` changes
  it, run `mise run plugin-types` and commit both; `mise run plugin` fails when they differ.
- **Recorded answers.** `scripts/record_plugin_responses.sh` runs `target serve` on fixtures
  and writes `src/__testUtils__/recorded/`. The component tests replay them through a mock
  service worker, so the client under test is the real one. Every recording is a whole
  answer, those of `generated-large` (10,000 entities) included: a page of the targets holds
  its rows, the groups they cite and the facet values, about 42 kB for five rows, and the
  dossier of its first target, whose blast radius is thousands of entities, holds the first
  20 items of every list beside its count (`listLimit`), about 150 kB.
- **In a browser.** [Run the plugin in a browser](../../docs/how-to/run-the-plugin-in-a-browser.md):
  the test application with `target serve` behind its proxy.
- **The canvas.** Cytoscape.js draws on a canvas, which jsdom has not: the component tests
  check what is handed to Cytoscape.js, and one test lays a graph out headless with dagre.
