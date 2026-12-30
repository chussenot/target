---
title: Kubernetes manifests
description: Every setting of the kustomize base in deploy/kubernetes, which ones an overlay has to replace, and what the sizes are based on.
audience: users, maintainers
status: active
updated: 2026-12-30
---

# Kubernetes manifests

The base is [`deploy/kubernetes`](../../deploy/kubernetes). Every object is named `target`, except the
claim, and is labelled `app.kubernetes.io/name: target` and `app.kubernetes.io/part-of: target`.

## Replace in your overlay

| Setting | Object | In the base |
|---|---|---|
| namespace | all | none |
| image | Deployment | `target:0.2.0`, on no registry |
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

## What the sizes are based on

The requests and limits are sized for 10,000 entities, from the
[performance baseline](../explanation/studies/performance-baseline.md): the service holds 100 to
220 MB there, and one ingest peaks at 290 MB as a command. The memory of a refresh inside the
service, which keeps two analyses while it reads a third snapshot, was not measured: the limit
leaves room for it and is not a measured bound.

The image and the smoke test: [Development harness](harness.md#the-image). To adapt the base:
[Write a kustomize overlay](../how-to/write-a-kustomize-overlay.md). Why it is drawn this way:
[Architecture](../explanation/architecture.md#9-deployment) §9.
