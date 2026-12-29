---
title: "ADR 0014: A provider consuming its own API is not a cycle"
description: "Gap in brief §3.2."
status: proposed
updated: 2026-12-29
---

# ADR 0014: A provider consuming its own API is not a cycle

## Context

With `providesApi` reversed (API requires provider) and `consumesApi` (consumer requires API), a
component that declares both for one API forms a two-node strongly connected component. It would
be reported as a mutual dependency and labelled `cycle member`, which is noise.

## Decision

When a component is the **only** provider of an API it also consumes, the consumption edge is
excluded from D and reported by coverage as `self-consumption`. When the API has other
providers, the edge is kept (it is the only record that the component needs them), and a cycle
formed this way carries the note "via a multi-provider API". Other cycles through APIs are real.

## Alternatives

| Option | Price |
|---|---|
| Exclude only for a sole provider (chosen) | One conditional rule to specify and test |
| Keep and filter cycles of this shape | Edge still distorts betweenness and depth |
| Keep as is | False cycles |
