---
title: Kubernetes manifests
description: Every setting of the kustomize base in deploy/kubernetes, which ones an overlay has to replace, and what the sizes are based on.
audience: users, maintainers
status: active
updated: 2027-01-01
---

# Kubernetes manifests

The base is [`deploy/kubernetes`](../../deploy/kubernetes). Every object is named `target`, except the
claim, and is labelled `app.kubernetes.io/name: target` and `app.kubernetes.io/part-of: target`.

## Replace in your overlay

| Setting | Object | In the base |
|---|---|---|
| namespace | all | none |
| image | Deployment | `target:0.3.1`, on no registry |
| `TARGET_CATALOG_URL` | Deployment | `https://backstage.example.com` |
| pods allowed in | NetworkPolicy | `app.kubernetes.io/name: backstage`, in the same namespace |

## Create yourself

| Object | Name | Keys |
|---|---|---|
| Secret | `target` | `TARGET_CATALOG_TOKEN`, `TARGET_API_TOKEN` |

## Deployment

| Setting | Value |
|---|---|
| replicas, strategy | 1, `Recreate`: the snapshot store assumes one writer |
| arguments | `serve --listen 0.0.0.0:8080 --threads 2` |
| `TARGET_DATA_DIR` | `/data` |
| port | `http`, 8080 |
| liveness | `/healthz`, every 10 s, 2 s to answer |
| readiness | `/readyz`, every 5 s, 2 s to answer |
| requests | 250m CPU, 384Mi |
| limits | 2 CPU, 1Gi |
| user, group, volume group | 65532, not root |
| container | read-only root filesystem, no privilege escalation, every capability dropped |
| seccomp profile | `RuntimeDefault` |
| service account token | not mounted |
| volume | `data`, from the claim `target-data`, on `/data`: the only writable path |

## Other objects

| Object | Holds |
|---|---|
| Service `target` | port 8080 to the port `http`: where the Backstage proxy sends what it forwards |
| PersistentVolumeClaim `target-data` | 2Gi, `ReadWriteOnce`, for the snapshot files. An `emptyDir` in its place serves without history |
| NetworkPolicy `target` | ingress on the port `http`, from the pods above; egress is not restricted |

## The proposals directory

Optional, and not in the base: the component [`deploy/kubernetes/proposals`](../../deploy/kubernetes/proposals/kustomization.yaml),
which an overlay names under `components`. It adds to the Deployment, and to nothing else:

| Setting | Value |
|---|---|
| volume | `proposals`, from the ConfigMap `target-proposals`, which you write. `optional`: the pod starts without it, on an empty directory |
| mount | `/proposals`, read-only, the whole volume |
| `TARGET_PROPOSALS_DIR` | `/proposals` |

It adds no container, no permission and no token. `TARGET_ALLOWED_ENVIRONMENTS` is not set: without it every
package is refused. To fill the directory, or to take it from another volume:
[Bring a proposals directory to the service](../how-to/bring-a-proposals-directory-to-the-service.md).

## What the sizes are based on

The requests and limits are sized for 10,000 entities, from the
[performance baseline](../explanation/studies/performance-baseline.md): the service holds 100 to
220 MB there, and one ingest peaks at 290 MB as a command. A refresh, which keeps two analyses while it reads a third snapshot, was measured
later, with this image and under requests ([performance at scale](../explanation/studies/performance-at-scale.md)):

| Entities | Peak memory | Limit |
|---|---|---|
| 10,000 | 449 MB | 1Gi, the value of the base |
| 50,000 | 2.24 GB | 3Gi. With 1Gi the service is killed before its first snapshot |

These are lower bounds: the generated catalogs hold stub API definitions, and a real one sends whole documents. Watch
the memory of the pod over its first refreshes.

The image and the smoke test: [Development harness](harness.md#the-image). To adapt the base:
[Write a kustomize overlay](../how-to/write-a-kustomize-overlay.md). Why it is drawn this way:
[Architecture](../explanation/architecture.md#9-deployment) §9.
