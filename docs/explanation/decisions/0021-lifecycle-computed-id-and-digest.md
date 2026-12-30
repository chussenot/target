---
title: "ADR 0021: No lifecycle state is stored; a proposal has an id derived from its question and a digest of its content"
description: "Confirms change brief §5.4, defines the id, the digest and the comparison of origins, and renames 'origin drift', since drift already has a meaning."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0021: No lifecycle state is stored; a proposal has an id derived from its question and a digest of its content

## Context

[Change brief](../brief-experiment-proposals.md) §5.4: none of the seven states people name
is stored by TARGET; a proposal has a deterministic id, stable across snapshots and usable in
a Kubernetes resource name, and a digest that is its version. The brief does not say how the
id is derived, what the digest covers, or what comparing an origin compares.

Evidence:

- [Litmus pod deletion semantics](../studies/litmus-pod-delete-semantics.md), question 7:
  Litmus names the ChaosResult `<engine>-<experiment>` and the runner pod `<engine>-runner`
  (ran). A `Stopped` result keeps only the `chaosUID` label, so the engine name is the one
  thing that always links a result to what was applied.
- A Kubernetes name used as a DNS label, and any label value, holds at most 63 characters. A
  SHA-256 in hexadecimal has 64: a label cannot hold a digest.
- [Workload hints and downloads](../studies/workload-hints-and-downloads.md): a hint in `raw`
  can change without a new snapshot (ran).
- [The glossary](../../reference/glossary.md) gives "drift" one meaning: the catalog changed
  while it was being read.

Not verified: whether Litmus copies the engine name into a label value somewhere. The length
budget below holds either way.

## Decision

Confirm §5.4. TARGET stores no state. `target proposal status` and the routes compute, for
each stored proposal, three independent facts, and never fold them into one word:

| Fact | Values | Computed from |
|---|---|---|
| completeness | `complete`, or `incomplete` with each reason | the file alone |
| origin | `current`, `changed` with each difference, `gone`, `unknown` | the origin in the file, against the label recomputed on the served snapshot under the current analysis configuration |
| results | the result files that name this id, each marked as of this digest or of another | the result files |

"Approved" and "exported" are not facts TARGET has
([ADR 0020](0020-proposals-are-files.md)): the first is the merge, the second is a function
anyone can call.

**The id** names the question, not the answer:

```text
key  = canonical JSON of {"fault": "pod-delete", "hypothesis": "replica-tolerance",
                          "label": <label id>, "target": <target ref of the origin>}
id   = "tgt-" + slug + "-" + the first 10 hexadecimal characters of SHA-256(key)
slug = the name of the target ref, every character outside [a-z0-9] replaced by "-",
       runs of "-" merged, cut to 20 characters, "-" trimmed at both ends
```

The hypothesis kind in the key is `replica-tolerance`. The change brief names the hypothesis
"redundancy", a word the wording rule forbids in any output of the tool: Gate 3 renamed the
kind before any id existed (decision 3). Renaming it later would rename every stored proposal,
engine and result file.

With an empty slug the id is `tgt-<hash>`. An id has at most 35 characters, starts with a
letter and is a DNS-1123 label. It holds no snapshot id, threshold, evidence or environment,
so it is the same on every snapshot. Validation recomputes it and refuses a file whose id
does not follow from its origin.

**The digest** is SHA-256 over the canonical JSON of the whole parsed document, the id
included ([ADR 0019](0019-rust-types-are-the-schema.md)). Any change to the file's content is
a new version, a change of title included. A draft has a digest too.

**Names in the package** derive from both:

| Name | Form | Longest |
|---|---|---|
| ChaosEngine | `<id>-<first 12 hexadecimal characters of the digest>` | 48 |
| ChaosResult, named by Litmus | `<engine>-pod-delete` | 59 |
| Runner pod, named by Litmus | `<engine>-runner` | 55 |

The label `target.internal/proposal-digest` holds the same 12 characters; the whole digest
goes in an annotation ([ADR 0023](0023-inert-export-without-owner-opt-in.md)).

**Comparing an origin.** `gone`: the target ref is not in the served snapshot. `changed`: the
target no longer carries the label, or the analysis configuration differs, or a value of the
evidence copied in the origin differs (thresholds, value, rank, population, counts), each
named. `current`: none of these; the snapshot id may differ. `unknown`: no snapshot is
served. The status is called **origin: changed**, not "drift".

**Its blind spot.** The comparison reads `content` of the snapshot. A workload hint lives in
`raw` and is not compared: a proposal can be `current` while the namespace it copied is no
longer what the catalog says ([ADR 0024](0024-workload-hints-from-raw.md)).

Regeneration never rewrites a stored proposal: `proposal draft` prints a draft, and a person
compares.

## Alternatives

| Option | Price |
|---|---|
| Id from target, label, hypothesis and fault; digest of the whole document (chosen) | One id per question: two stored proposals for the same target and label, say for two environments, share an id and are refused as duplicates in one directory. A typo fixed in the description is a new version, and earlier results show as of another digest. Twelve characters of digest in a name: a collision between two versions of one proposal is possible in principle, at 48 bits |
| A random or time-based id | Unique without rules. Two runs of `draft` differ, against the determinism rule, and the id says nothing |
| Id from the entity name alone | Readable. Two labels on one target, or `checkout` in two catalog namespaces, collide |
| Environment in the id | One proposal per environment. The environment is `supplied`: a draft has none, so the id would change when a person completes the file, and a result would bind to a moving name |
| Digest over the fields the export reads only | A description can change without a new version. A second definition of "the content" to maintain, and a reviewer cannot tell from the diff whether the version moved |
| A stored status field | One word to show. Something must write it, which is a write path, and it is wrong the day the snapshot changes |

## Consequences

- One stored proposal per id and directory, accepted at Gate 3 (decision 7). A second
  environment is a later version of the same file, or another directory.
- The brief's "origin drift" becomes "origin: changed" everywhere, acceptance point 9
  included.
- A result binds to the engine name, so to the id and to twelve characters of the digest;
  `result attach` holds the proposal file and records the whole digest
  ([ADR 0025](0025-results-come-in-by-file.md)).
- The status of a proposal depends on the snapshot served, so it carries the response
  envelope; the proposal itself does not ([ADR 0028](0028-package-as-one-json-document.md)).
