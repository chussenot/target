---
title: "ADR 0026: The contract is target.internal/v1alpha1, and the source of a field sits in a separate resolution section"
description: "Decides the two points change brief §0 and §6 leave to an ADR, and renames the Target section of §6, since target already has a meaning."
audience: contributors
status: approved
updated: 2026-12-31
---

# ADR 0026: The contract is target.internal/v1alpha1, and the source of a field sits in a separate resolution section

## Context

[Change brief](../brief-experiment-proposals.md) §0 asks for the API group of the contract in
an ADR, "not a Kubernetes API group in use". §6 asks whether the source of a field (§4.3:
`declared`, `supplied`, `inferred`, `missing`) sits beside its value or in a separate
resolution section, and notes that the second keeps the adapter reading plain values. §6 also
names a section "Target", for the environment, the namespace, the workload kind and the
selector.

Facts used: `.internal` is reserved for private use and is never delegated in the public DNS.
The same prefix is needed for the labels and annotations the export writes, and a label key
prefix must be a DNS subdomain. [The glossary](../../reference/glossary.md) gives "target"
one meaning: a Component, an API or a Resource whose type is not excluded. Nothing here was
run: these are choices of naming and of shape.

## Decision

**Identity.**

| Document | `apiVersion` | `kind` |
|---|---|---|
| Proposal | `target.internal/v1alpha1` | `ResilienceExperimentProposal` |
| Result | `target.internal/v1alpha1` | `ResilienceExperimentResult` |
| Manifest of a package | `target.internal/v1alpha1` | `LitmusPackage` |

The group is not served by any API server and no CRD is written for it: these are files.
`v1alpha1` says the shape may change before a `v1`. Labels and annotations of the export use
the prefix `target.internal/`.

**The section §6 calls "Target" is named `workload`.** The target of a proposal is the
catalog entity of its origin; the workload is what a person says runs it.

**Resolution.** The sections of the document hold plain values. A separate `resolution`
section holds one entry for each field that states a fact about the world the catalog may or
may not know: the environment, the namespace, the workload kind, the selector, the service
account, and each probe URL.

| Entry field | Holds |
|---|---|
| `field` | the path of the value in the document |
| `source` | `declared`, `supplied`, `inferred` or `missing` |
| `rule` | for `declared` and `inferred`: the rule id ([ADR 0024](0024-workload-hints-from-raw.md)) |
| `evidence` | for `declared`: the annotation key and its text; for `inferred`: the reasoning |
| `suggestion` | for `inferred` only: the guessed value |

- **A guessed value is never in the plain sections.** With `inferred` or `missing` the field
  is absent, and the suggestion sits in the entry. The adapter cannot read a guess.
- A person completes a field by writing the value and setting the entry to `supplied`.
- Validation holds the two sections together: a value without an entry, an entry without a
  field, a value under `inferred` or `missing`, and a `declared` value that does not follow
  from its rule and evidence are each refused with a reason.
- **Completeness has a type.** `target-proposal` turns a valid, complete document into a
  `CompleteProposal`, which nothing else can construct. `target-litmus` takes only that.
- **The fault and the probe timings have no entry.** They are not facts about the world: a
  draft writes the defaults of the hypothesis kind, stated in the reference, and they are
  reviewed with the file. This narrows "every field the export needs has one of four
  sources" (§4.3) to the fields above, and was listed at Gate 3.

## Alternatives

Identity:

| Option | Price |
|---|---|
| `target.internal` (chosen) | Reads like a host name of someone's network. Nothing owns it, so nothing vouches for it either: another tool could pick the same group |
| A domain the operator owns | The usual convention, and unambiguous. The operator has named none (§0 is blank), and changing the group later renames every label of every package already exported |
| `target.dev`, `target.io` | Short. Domains that belong to someone else |
| No `apiVersion` and `kind`, a `schemaVersion` number as in snapshots | One field. A proposal, a result and a package manifest lying in one directory are told apart by file name only |

Resolution:

| Option | Price |
|---|---|
| A separate section; guesses kept out of the values (chosen) | Two places to edit to complete one field, and validation must hold them together. A reader of the YAML sees a value and looks elsewhere for where it came from |
| The source beside each value (`namespace: {value: shop, source: declared}`) | One place to edit, nothing to keep in step. Every reader, the adapter first, unwraps each field, and an `inferred` value sits where a careless reader takes it for a value |
| Sources as YAML comments | The most readable file. Lost by any tool that parses and writes the document, and outside the digest |
| An entry for every field, fault and timings included | §4.3 to the letter. Every draft is then blocked on a dozen confirmations of defaults, or a fifth source, "default", joins the four |

## Consequences

- The plugin marks each field of a draft with its source by joining the two sections, which
  is acceptance point 1.
- Acceptance point 4, "one `inferred` field blocks the export", is a property of the type:
  no `CompleteProposal` exists for such a document.
- Gate 3 kept `target.internal` (decision 5). The recommendation was a domain the operator
  owns, if there is one: none is known to the author, so the choice was made firm by the
  author of the packet, not by the operator. The contract is built with it. Another
  domain changes the three strings and the label prefix, and every file already written with them: it
  is costly once a package has been exported.
- The reference pages of the contract use "workload" for the section and keep "target" for
  the entity.
