---
title: Deploy on Kubernetes
description: Build the image, write an overlay on the kustomize base, bring the Secret from your secret store, and know what was not tested before you deploy.
audience: users, maintainers
status: active
updated: 2026-12-30
---

# Deploy on Kubernetes

One container on Kubernetes, one replica.

## Before you start

Docker, for the image and for the smoke test. Read
[what is known before you deploy](#known-before-you-deploy): the image is pushed nowhere and
several properties were not tested.

## 1. Build the image and try it

```sh
mise run image    # target:0.1.0 from the Dockerfile: one static binary on no base image; needs Docker
mise run smoke    # the image and deploy/kubernetes on a kind cluster, checked and removed; needs Docker
```

Push the image to a registry your cluster pulls from: nothing here does it.

## 2. Write an overlay

[`deploy/kubernetes`](../../deploy/kubernetes) is a kustomize base: a Deployment (not root,
read-only root filesystem, `/data` the only writable path), a Service, a
PersistentVolumeClaim for the snapshot history and a NetworkPolicy. An overlay of yours sets
the namespace, the image, the catalog URL and the label of your Backstage pods.
[`deploy/smoke`](../../deploy/smoke) is an example of one, for the test.

Without a volume the history is lost at a restart and the current snapshot is read again from
the catalog.

## 3. Create the Secret

The Secret `target`, with the keys `TARGET_CATALOG_TOKEN` and `TARGET_API_TOKEN`, is in no
manifest and comes from your secret store.

## 4. Apply

```sh
kubectl apply --kustomize <your overlay>
```

Then configure the proxy of your Backstage towards the Service:
[the plugin's README](../../plugins/backstage-plugin-target/README.md).

## Known before you deploy

[Risks](../explanation/risks.md), R22 and R26 to R33:

- The image is built here and pushed nowhere, and the smoke test runs in no CI workflow.
- The binary of the image is linked against musl and measured about twice as slow as the one
  the performance baseline measured. What to do about it is an open decision.
- The NetworkPolicy is applied by the smoke test; whether a cluster enforces it was not tested.
  The proxy reaches the service over plain HTTP.
- The memory limit of 1 Gi is room left, not a measured bound: the service was not measured
  during a refresh.

## Details

What the image holds, what each manifest holds, the sizing and what the smoke test checks:
[Development harness](../reference/harness.md#the-image), "The image", "The manifests" and
"Deployment smoke test". Why it is deployed this way:
[Architecture](../explanation/architecture.md#9-deployment) §9.
