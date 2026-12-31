---
title: Experiment proposals review
description: The independent review of the change "experiment proposals" before the experiment gate, each finding with its resolution and commit, the second pass over the resolutions, and what no reviewer checked.
audience: maintainers
status: active
updated: 2026-12-31
---

# Experiment proposals review

**Date:** 2026-12-31. **Bead:** `tgt-xp-6.5`. **Tree reviewed:** `5788e5b`; second pass on `44590a3`.

**Outcome: no blocker.** The first pass found six major and ten minor findings, the second pass one major and
two minor. All are resolved. The resolutions of the first pass on the product were read again by the reviewer
who had made the findings. **Those on the documentation, and those of the second pass, were not**: there,
"resolved" means changed and tested by the one who changed it.

## Scope

Two reviewers, each from a fresh context, who had written none of the code. They edited nothing.

- **Product**: the code against the specs of the change and the boundaries of
  [ADR 0017](../decisions/0017-litmus-resources-as-files.md), by trying to break the binary with real inputs.
- **Claims**: the eleven acceptance points of [change brief](../brief-experiment-proposals.md) §14, the
  numbers of the studies, the wording, and whether a person can take the experiment gate with the guides alone.

## First pass, the product

| Finding | Resolution | Commit |
|---|---|---|
| **Major.** An errored run could read `contradicts`: Litmus writes `Stopped` over the error when a probe had failed, and keeps `errorOutput` | An `errorOutput` reads `inconclusive`, whatever the verdict. The 36 kept ChaosResults read as recorded | `cc4b170` |
| **Major.** One malformed file of 258 KB in the proposals directory made every stored route answer 503; reasons were unbounded | 100 reasons a file, 20 probes a proposal, 16 MiB read a directory; a file left aside is named | `3014279`, `127519f` |
| Minor. A stored result could read `supports` against its own probes | Refused as inconsistent. This is not authenticity: whoever writes a consistent file by hand is still read | `93cb73c`, `2783354` |
| Minor. An empty or impossible service account was exported | Refused at the export | `661a389` |
| Minor. Selectors Kubernetes refuses were exported | The label grammar and its limits | `661a389` |
| Minor. A result dropped the workload Litmus says it selected | Shown, for a person to compare; it changes no reading | `79135ac` |

The reviewer also noted that a secret in the path of a probe URL cannot be recognised. It is recorded, not
fixed: [ADR 0027](../decisions/0027-http-probes-get-only.md) (`00999dc`).

## First pass, the claims

| Finding | Resolution | Commit |
|---|---|---|
| **Major.** After a `contradicts`, the pages sent the reader to a log that the abort had deleted | The README of the package follows the log to a file during the run | `4085aec` |
| **Major.** The README did not say when a run has ended, what to send back, or how to clean up | Sections added; `litmus-run` executes their commands as written | `4085aec`, `c6e354f` |
| **Major.** The prerequisites of the namespace were listed and could not be acted on | [Prepare a namespace for an experiment](../../how-to/prepare-a-namespace-for-an-experiment.md) | `4085aec` |
| **Major.** No page told the operator how to take the gate | [Take the experiment gate](../../how-to/take-the-experiment-gate.md) | `4085aec` |
| Minor. Points 7 and 10 of the demo could print `ok` on less than they claim | Checked by name, with a failing case each | `1c08000` |
| Minor. The study did not say which evidence was not kept, nor which outages its table leaves out | Said | `74bed27` |
| Minor. `status.md` dated old rows as current | Dated by group | `74bed27` |
| Minor. A tutorial and a spike pointed at the wrong thing | Corrected | `0a5d0d1`, `74bed27` |

## Second pass, on the resolutions

The six reproductions of the first pass fail as they should. Three findings on what the resolutions added:

| Finding | Resolution | Commit |
|---|---|---|
| **Major.** The answer for a hostile directory reached 124 MB, and ten slow clients held 1,330 MiB, above the 1 GiB of the manifests | In a directory answer, 10 reasons a file, 256 bytes of the author's text in a reason, 1 MiB of reasons in all. A rebuild of that directory: 1.4 MB, and 72 MiB with ten slow clients; 361 MiB for the worst directory measured since | `5e4f851` |
| Minor. A stored result could carry an explanation that belongs to another reading | A set of allowed lines for each reading; `supports` needs a hypothesis probe | `5f57827` |
| Minor. Two false reasons beside a full list | The parameters of another fault are not judged | `5e4f851` |

## What the reviewers tried and could not break

- No route answers another method than `GET`, and no request widens the allow-list.
- No field of a proposal injects YAML, shell or Markdown into a package; every engine is written stopped.
- Alias bombs, deep nesting, duplicate keys, links out of the directory and files that change during the
  read: no panic, no path escape.
- Seven rules broken one at a time in a scratch copy: a test went red each time.
- The wording rules, the sentence about the package, and the absence of Datadog hold in the pages searched.
- Every cell of the table of attempts was computed again from the kept records, and agrees.

## Not checked by any reviewer

- A run on a cluster, and an errored run on a real Litmus: that finding rests on the source of Litmus 3.33.0.
- The plugin beyond reading part of its source; its tests were run by the authors.
- A link swapped between the check and the opening of a file, and an export killed midway.
- The pages the change did not touch.

What was run on the final tree is in [Status](../../reference/status.md).
