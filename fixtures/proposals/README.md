---
title: The set proposals
description: The proposal files the tests of the experiment proposal contract read, what each one differs by from complete, what validation says of it, the golden packages of those the export takes, and the golden drafts.
status: active
updated: 2026-12-31
---

# The set `proposals`

Experiment proposals, written by hand, one file each, and the [golden drafts](#golden-drafts). A scenario of the change
`experiment-proposals` names a file by its name without the extension: `complete`,
`invalid/share-100`.

`complete` is the draft of `component:default/hub-selector` under `potential-spof`, completed:
the four facts no catalog holds are `supplied`, and its environment is in its own list. **Every
other file, the golden drafts aside, is `complete` with the difference its name states**, and
`crates/target-proposal/tests/fixtures.rs` holds the exact list of paths at which each differs.
A change of `complete` is therefore made in every file.

The snapshot id of these origins is a placeholder: no fixture has that snapshot. The evidence
follows from the shape of `hub-selector` in the design of the change: five consumers, and the
API it alone provides.

The files are in the form the YAML writer of the contract gives, so they hold no comment.
No value in them is a credential: `secret` and `not-a-real-token` are there to check that no
output prints them.

## Valid

| File | Differs by | Completeness |
|---|---|---|
| `complete` | | complete |
| `complete-json` | nothing: the same document as JSON, with the same digest | complete |
| `complete-retitled` | its title: the same id, another digest | complete |
| `draft-as-generated` | the environment, the workload kind, the service account and the probe URL are `missing`, no environment is allowed yet, and a check is one attempt, the default of a draft: `complete` keeps the 3 it was completed with | incomplete, four reasons |
| `one-inferred` | it is the draft of `hub-name`, completed but for its selector, still `inferred` | incomplete, one reason |
| `environment-unlisted` | its environment, `prd-eu`, is not in its own list | incomplete, one reason |
| `selector-set-based`, `selector-multi` | they are the drafts of `hub-set` and `hub-multi`, completed: selectors the export will refuse | complete |
| `selector-not-equal`, `selector-double-equal`, `selector-empty-value` | their selector, supplied: `app!=hub-selector`, `app==hub-selector`, `app=` | complete |
| `kind-statefulset`, `kind-daemonset` | their workload kind | complete |
| `litmus-other-version` | it asks for Litmus `3.32.0` | complete |
| `two-probes` | a second probe, `second`, on another path of the same workload | complete |
| `markup-title` | its title and its description hold HTML and a `javascript:` link | complete |

## Invalid

`fault-unknown` asks for the fault `network-latency`. It is outside `invalid/` because the
export has a refusal of its own for it. The others are one file for each rule:

| File of `invalid/` | Breaks |
|---|---|
| `unknown-field`, `status-field`, `float-duration`, `probe-header`, `probe-post` | the shape of the document: a field or a value the contract does not have |
| `wrong-id` | the id must follow from the origin |
| `value-under-inferred`, `value-without-entry`, `entry-without-field`, `declared-not-following` | the values and `resolution` must agree |
| `probe-userinfo`, `probe-query`, `probe-template`, `probe-ftp` | the URL of a probe |
| `share-100`, `duration-over-bound`, `interval-under-bound` | the bounds of the fault |

## Golden packages

`<name>/golden/` is the package `target proposal export` writes for a file the export takes:
`complete`, `complete-retitled` and `markup-title`. `complete-json` gives the package of `complete`.
The export takes `two-probes` too, which has no golden package.
The test `golden_package` of `crates/target-litmus/tests/golden.rs` compares bytes and never writes
a golden file by itself; `crates/target-cli/tests/proposal_export.rs` holds the command to the same
files. After a change of the package that is meant, write them again and read the diff, which is
what somebody will apply:

```sh
TARGET_UPDATE_GOLDEN=1 mise x -- cargo test --locked -p target-litmus --test golden golden_package
```

A golden package holds the tool version: a version bump rewrites all of them. Its `README.md` is
exempt from the front matter gate (`scripts/check-docs.sh`).

## Golden drafts

`drafts/<fixture>/<kind>-default-<name>.yaml` and `.json` are what `target proposal draft` prints for
a target of a catalog of [`../backstage/`](../README.md): the twelve targets listed in
`crates/target-cli/tests/proposal_draft.rs`, which compares them byte for byte. They are written by
the command, never by hand, and hold the real snapshot id. `resource:default/cache` needs
`--potential-spof-floor 2`; the others take the default configuration. After a change that is meant:

```bash
TARGET_UPDATE_GOLDEN=1 mise x -- cargo test --locked -p target-cli --test proposal_draft golden_drafts
```

Then read the diff. A version bump rewrites them all.
