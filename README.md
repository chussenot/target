---
title: TARGET
description: Backstage topology and structural resilience intelligence.
status: active
updated: 2026-12-29
---

# TARGET

Where should we look first when we investigate resilience? TARGET turns a Backstage
Software Catalog into a typed dependency graph, ranks the structurally important
components, APIs, resources and edges, and explains each one in a dossier. It describes
and prioritizes. It never executes anything.

Implemented so far: `target ingest` (from a catalog or from files), `target coverage` and
`target targets` (the ranked targets with their labels and evidence).
See [the demo commands](docs/demo.md), [status](docs/STATUS.md) and [the brief](docs/BRIEF.md).
