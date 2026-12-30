---
title: Vendored files of Litmus 3.33.0
description: Where the two upstream files of this directory come from, their SHA-256, and the test that recomputes them.
---

# Vendored files of Litmus 3.33.0

Two files of Litmus, byte for byte as published. Never edit them: a change of one byte fails
`mise run check` (`scripts/vendor_test.sh`, in `lint-scripts`).

| File | Source | SHA-256 |
|---|---|---|
| `pod-delete-fault.yaml` | <https://raw.githubusercontent.com/litmuschaos/chaos-charts/3.33.0/faults/kubernetes/pod-delete/fault.yaml>, tag `3.33.0` of `chaos-charts` (commit `ce7338e`) | `f9c236981d17c1ad90a15031e9021b0748fa2b8f97697074eaed4e725f0a54f0` |
| `litmus-operator-v3.33.0.yaml` | <https://litmuschaos.github.io/litmus/litmus-operator-v3.33.0.yaml>. On GitHub Pages, not in the tree at the tag: addressable by URL and hash only | `0e91c8b555d92ae04464813dd65f7aac2df279731670116f9a67678616a5a8d4` |

- `pod-delete-fault.yaml` is the ChaosExperiment a package carries.
- `litmus-operator-v3.33.0.yaml` is the installation file: the namespace, the service account,
  the cluster role and the operator, then the three CRDs. The CRDs are read by tests; the whole
  file is what `mise run litmus` installs on the kind cluster of the harness.

`SHA256SUMS` holds the hashes the test reads. Both files are under the Apache License 2.0 of
the Litmus project. Why these two, and what a bump means: ADR 0022, "Pins, by content"
(`docs/explanation/decisions/0022-operator-mode-litmus-3-33.md`).
