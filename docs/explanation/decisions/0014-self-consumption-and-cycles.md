---
title: "ADR 0014: A provider consuming its own API is not a cycle"
description: "Gap in brief §3.2."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0014: A provider consuming its own API is not a cycle

## Context

With `providesApi` reversed (API requires provider), a component that also requires the API it
provides forms a two-node strongly connected component and would be labelled `cycle member`.
It can require it through `consumesApi` or through `dependsOn` (ADR 0016).

## Decision

Provider sets are read from the snapshot, before any type filter or mask.

1. **Sole provider.** When a component is the only provider of an API, every edge from that
   component to that API, whatever its class, is left out of D and reported by coverage as
   `self-consumption`.
2. **Several providers.** The edge is kept: it is the only record that the component needs the
   other providers. A strongly connected component made of exactly one component and APIs it
   provides is not reported as a cycle and gives no `cycle member` label; coverage reports it.
3. Any larger cycle is reported, with the note "through a multi-provider API" when it holds one.

## Alternatives

| Option | Price |
|---|---|
| Rules above (chosen) | Two conditional rules to specify and fixture |
| Drop the edge in every case | With two providers, the self-consuming one loses its declared need for the other |
| Keep everything | False cycles on a common, legitimate pattern |
