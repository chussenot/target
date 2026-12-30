---
title: The proposals directories
description: The directories of stored proposals and result files the tests of the reader and of the status read, and where each file comes from.
status: active
updated: 2026-12-30
---

# The proposals directories

Each directory here is a whole proposals directory, as `target` reads one: proposals with their result
files beside them. Nothing writes in them.

| File of `stored` | Is |
|---|---|
| `complete.yaml`, `one-inferred.yaml` | the files of the set [`proposals`](../proposals/README.md) |
| `tgt-hub-selector-97126965a5.18c3d539ec27.result.yaml` | the golden result of [`pass`](../litmus/README.md#golden-results): of the stored version, it reads `supports` |
| `tgt-hub-selector-97126965a5.8b846057787f.result.yaml` | the golden result of `stopped-hypothesis-retitled`: it names the digest of `complete-retitled`, another version, and reads `contradicts` |
| `broken.yaml` | does not parse |

`stored-duplicate` holds `complete.yaml` and `complete-retitled.yaml`: two files, one `id`.

They are copies: `crates/target-cli/tests/proposals_directory.rs` holds each to the bytes of its source, so
a change of the source is made here too.
