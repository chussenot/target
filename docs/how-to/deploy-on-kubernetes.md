---
title: Deploy on Kubernetes
description: Build the image, write an overlay on the kustomize base, bring the Secret from your secret store, and know what was not tested before you deploy.
audience: users, maintainers
status: active
updated: 2027-01-01
---

# Deploy on Kubernetes

One container on Kubernetes, one replica.

## Before you start

Docker, for the image and for the smoke test. Read
[what is known before you deploy](#known-before-you-deploy): the image is pushed nowhere and
several properties were not tested.

## 1. Build the image and try it

```sh
mise run image    # builds target:0.3.1
mise run smoke    # deploys it on a throwaway kind namespace and checks it
```

Push the image to a registry your cluster pulls from: nothing here does it.

## 2. Write an overlay

[`deploy/kubernetes`](../../deploy/kubernetes) is a kustomize base. An overlay of yours sets the
namespace, the image, the catalog URL and the label of your Backstage pods:
[Write a kustomize overlay](write-a-kustomize-overlay.md).
[`deploy/smoke`](../../deploy/smoke) is an example of one, for the test.

## 3. Create the Secret

The Secret `target`, with the keys `TARGET_CATALOG_TOKEN` and `TARGET_API_TOKEN`, is in no
manifest and comes from your secret store. Create it in the namespace of the overlay, before
you apply.

## 4. Apply

```sh
kubectl kustomize <your overlay>          # read what will be applied
kubectl apply --kustomize <your overlay>
kubectl --namespace <yours> rollout status deployment/target
```

The rollout ends when `/readyz` answers `200`, so when a snapshot is served. No overlay for a
real cluster was applied here: the smoke test applies its own, on kind.

To serve stored experiment proposals too, which is optional:
[Bring a proposals directory to the service](bring-a-proposals-directory-to-the-service.md).

Then configure the proxy of your Backstage towards the Service:
[Install the plugin in your Backstage](install-the-plugin.md).

## What commonly goes wrong

- **The pod does not start and the Secret is missing.** Create it in the namespace of the overlay.
- **The pod runs and is never ready.** It has no snapshot yet:
  [Troubleshoot](troubleshoot.md#the-service-is-not-ready).

## Known before you deploy

[Risks](../explanation/risks.md), R22 and R26 to R33:

- The image is built here and pushed nowhere, and the smoke test runs in no CI workflow.
- The binary of the image is linked against musl and measured about twice as slow as the one
  the performance baseline measured. What to do about it is an open decision.
- The NetworkPolicy is applied by the smoke test; whether a cluster enforces it was not tested.
  The proxy reaches the service over plain HTTP.
- The memory limit of 1 Gi is for 10,000 entities. It was not measured with the API definitions of a
  real catalog: [what the sizes are based on](../reference/kubernetes-manifests.md#what-the-sizes-are-based-on).

## Details

Every setting of the manifests, and what the sizes are based on:
[Kubernetes manifests](../reference/kubernetes-manifests.md). What the image holds and what the
smoke test checks: Development harness, [the image](../reference/harness.md#the-image) and
[the smoke test](../reference/harness.md#deployment-smoke-test). Why it is deployed this way:
[Architecture](../explanation/architecture.md#9-deployment) §9.

To try the whole path on your own machine first:
[Deploy it on a local Kubernetes cluster](../tutorials/06-deploy-on-a-local-cluster.md).
