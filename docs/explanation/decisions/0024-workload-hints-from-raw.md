---
title: "ADR 0024: Workload hints are read from raw by a fixed rule table, and the proposal copies what it used"
description: "Confirms change brief §5.7 with the limits the study found, and settles two points where §4.3 and Backstage disagree."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0024: Workload hints are read from raw by a fixed rule table, and the proposal copies what it used

**Approved at Gate 3 on 2026-12-30**, subject to task 3.3 ([Gate 3](../reviews/gate-3.md),
decision 14). That run is done and contradicts nothing here
([Litmus confirmations](../studies/litmus-confirmations.md)): an engine whose selector is
`backstage.io/kubernetes-id=<x>`, the form this ADR reads or suggests, selects the pods that carry
the label. What the run could not settle stays open below: the count of declared hints and a live
ingest.

## Context

[Change brief](../brief-experiment-proposals.md) §5.7 reads the Kubernetes annotations of an
entity from `raw` of the snapshot, outside `content` and the id
([ADR 0005](0005-snapshot-files.md)), and leaves promotion into `content` to a gate. §4.3
gives each field one of four sources.

Evidence: [Workload hints and downloads](../studies/workload-hints-and-downloads.md), run on
the packages of Backstage 1.58.0 and on `target ingest`.

- Backstage sends the `backstage.io/kubernetes-label-selector` annotation as written when it
  is not empty, else `backstage.io/kubernetes-id=<id>`, else the same with the entity name.
  An empty value counts as absent. Without the namespace annotation it asks every namespace.
- The selector is the query Backstage lists thirteen object types with. It matches pods only
  if their owner put the label on the pod template. Nothing names a workload kind.
- `backstage.io/kubernetes-cluster` can name a cluster. It names an entry of one Backstage's
  configuration and binds in one of three locator modes.
- `raw` keeps all four annotations. A re-ingest with one annotation changed gave the same
  snapshot id and an untouched file: `raw` still held the old value.
- No fixture carries an annotation: 0 of 6,524 raw entities of `real-catalog`, whose
  anonymiser rebuilds `metadata` as name and namespace alone.

**Unknown: how many labelled targets of the real catalog declare a hint.** The operator's
count ([Count the workload hints](../../how-to/count-workload-hints.md)) has not been shared.
Not run: an ingest from a live catalog whose entities carry the annotations.

## Decision

Confirm §5.7. Generation reads `metadata.annotations` of the raw entity by this table and by
nothing else. For an API with one declared provider, the entity read is the provider.

| Field | Condition | Value | Source | Rule id |
|---|---|---|---|---|
| selector | `backstage.io/kubernetes-label-selector` not empty | the annotation text | `declared` | `backstage-kubernetes/label-selector` |
| selector | else `backstage.io/kubernetes-id` not empty | `backstage.io/kubernetes-id=<value>` | `declared` | `backstage-kubernetes/id` |
| selector | else | `backstage.io/kubernetes-id=<metadata.name>`, as a suggestion | `inferred`, blocks | `backstage-kubernetes/entity-name` |
| namespace | `backstage.io/kubernetes-namespace` not empty | the annotation text | `declared` | `backstage-kubernetes/namespace` |
| namespace | else | none: never `default`, never the catalog namespace | `missing` | |
| environment | always | none; `backstage.io/kubernetes-cluster`, when present, is shown as evidence | `missing` | `backstage-kubernetes/cluster-not-environment` |
| workload kind, probe address, service account | always | none | `missing` | |

- A value is copied as written, with its annotation key and the rule id, into the proposal.
  The proposal then needs neither the snapshot nor the catalog.
- When both selector annotations exist, the resolution says the id was ignored.
- A text that is not a valid label selector is `missing`, with the reason. A valid selector
  the adapter cannot express stays `declared`, and the export refuses it
  ([ADR 0023](0023-inert-export-without-owner-opt-in.md)).
- **The cluster annotation does not make the environment `declared`.** §4.3 says a cluster is
  never in the catalog; it can be. It is still not an environment: the environment stays
  `supplied`.
- **The entity name stays `inferred`.** It is what the Backstage backend does, and the
  Backstage frontend shows nothing without an annotation. A draft built on it is blocked
  until a person supplies the selector.
- A draft prints the first-ingest time of the snapshot beside the hints.

**Limits, to be stated wherever a hint is shown.**

- A hint is as old as the first ingest of that content. One that is added, changed or removed
  is not seen until a field of the model changes somewhere and a new snapshot is written.
- A snapshot id does not identify the hints: two data directories can hold one id with
  different `raw`. A draft is byte-identical for the same snapshot **file**.
- The comparison of origins does not read hints
  ([ADR 0021](0021-lifecycle-computed-id-and-digest.md)).
- A snapshot made from a canonical graph file has an empty `raw`: every hint is `missing`.

**Fixtures.** New ones, since the shape fixtures keep annotations out: one for each row of
the table, one with both selector annotations, one with an empty annotation, one set-based
selector, one API with a single provider that declares hints, one Resource with and one
without.

## Alternatives

| Option | Price |
|---|---|
| Read from `raw`, copy into the proposal (chosen) | Hints can be stale with no sign of it; a draft depends on the snapshot file and not only on its id; the comparison of origins is blind to them. No schema version, no new snapshot id, no existing byte changes |
| Promote the four annotations into `content` | Hints are fresh, hashed and compared. A new schema version, every snapshot id changes, and a catalog where annotations move gets a snapshot at each change. Brief §5.7 reserves it for a gate, and the operator's count should inform it |
| Read the catalog when a draft is asked | Always fresh. A draft is no longer a function of the snapshot: two runs can differ, and the command line would need the catalog token for a draft |
| Treat the entity name as `declared` | More drafts complete. TARGET would write a selector nobody wrote, the silent mapping §4.3 forbids |
| Treat the cluster annotation as the environment | One field fewer to supply. A configuration key of one Backstage would pass the allow-list as if a person had named the environment |

## Consequences

- Until the count is known, assume most drafts miss the selector and the namespace as well
  as the four fields no catalog holds ([risks](../risks.md), R39). The plugin and the
  commands are designed for the incomplete draft first.
- The package README says the selector is the one Backstage lists objects with, and that it
  selects pods only if they carry the label. It also says the reverse: a selector made from
  `backstage.io/kubernetes-id` matches every workload of the component that carries the label,
  not one of them, and the fault picks a pod among all
  ([ADR 0023](0023-inert-export-without-owner-opt-in.md), [R51](../risks.md)).
- `scripts/anonymise.py` drops annotations: a real catalog shared through it cannot test
  hints.
- Promotion into `content` stays open. Gate 3 kept the hints in `raw` (decision 10); the
  count on the real catalog, still asked of the operator before Slice 2, is what would reopen
  it.
