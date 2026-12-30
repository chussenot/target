---
title: "Spike: workload hints and downloads"
description: Disposable code of the study on Backstage's Kubernetes annotations, hints in `raw` and downloads through the proxy.
audience: contributors
status: complete
updated: 2026-12-30
---

# Spike: workload hints and downloads

Disposable code of the study `docs/explanation/studies/workload-hints-and-downloads.md`. Never production code.

| File | Shows | Run |
|---|---|---|
| `run.sh`, `entities-v*.yaml` | where a snapshot keeps Kubernetes annotations, and that `raw` stays that of the first ingest of a content | `./run.sh <target binary> <scratch dir>` |
| `k8s-rule-check.cjs` | the selector, namespace and clusters `@backstage/plugin-kubernetes-backend` 0.22.0 asks for, per annotation combination | `node k8s-rule-check.cjs <dir of unpacked npm tarballs>` |
| `proxy-check.cjs` | what the installed `@backstage/plugin-proxy-backend` 0.6.21 passes for YAML, JSON and tar bodies; the auth service is a stand-in | `node proxy-check.cjs` |

The tarballs are not in the repository: `plugin-kubernetes-backend-0.22.0.tgz` and
`plugin-kubernetes-common-0.10.0.tgz` from `registry.npmjs.org/@backstage/`, each unpacked into a
directory of its own name.
