---
title: Write a kustomize overlay
description: Adapt the kustomize base to your cluster with your image, catalog, network rule, volume and resources.
audience: users, maintainers
status: active
updated: 2026-12-30
---

# Write a kustomize overlay

Adapt [`deploy/kubernetes`](../../deploy/kubernetes) to your cluster without editing it.

Every overlay on this page was rendered with `kubectl kustomize`. None was applied to a cluster.

## Before you start

`kubectl`, a copy of the base beside your overlay, and an image in a registry your cluster pulls
from ([Deploy on Kubernetes](deploy-on-kubernetes.md)). The layout below:

```text
base/                  a copy of deploy/kubernetes
mine/kustomization.yaml
```

## Steps

1. Write `mine/kustomization.yaml`. Replace the image, the URL and the labels of your Backstage:

   ```yaml
   apiVersion: kustomize.config.k8s.io/v1beta1
   kind: Kustomization
   namespace: target
   resources:
     - ../base
   images:
     - name: target
       newName: registry.example.com/platform/target
       newTag: 0.1.0
   patches:
     - patch: |-
         apiVersion: apps/v1
         kind: Deployment
         metadata:
           name: target
         spec:
           template:
             spec:
               containers:
                 - name: target
                   env:
                     - name: TARGET_CATALOG_URL
                       value: https://backstage.internal.example.com
                   resources:
                     limits:
                       memory: 2Gi
     - target:
         kind: NetworkPolicy
         name: target
       patch: |-
         - op: replace
           path: /spec/ingress/0/from
           value:
             - namespaceSelector:
                 matchLabels:
                   kubernetes.io/metadata.name: backstage
               podSelector:
                 matchLabels:
                   app.kubernetes.io/name: backstage
   ```

   The base allows Backstage pods of **its own namespace** only. The `namespaceSelector` is what
   lets another namespace in.

2. To add a flag of `target serve`, append to the arguments. Add this under `patches`:

   ```yaml
     - target:
         kind: Deployment
         name: target
       patch: |-
         - op: add
           path: /spec/template/spec/containers/0/args/-
           value: --refresh-interval
         - op: add
           path: /spec/template/spec/containers/0/args/-
           value: "900"
   ```

3. Render it and read the result:

   ```sh
   kubectl kustomize mine
   ```

4. Create the Secret out of band, from your secret store. It is named `target`, has the keys
   `TARGET_CATALOG_TOKEN` and `TARGET_API_TOKEN`, and is never in the overlay.

## Without a persistent volume

The history is lost at each restart, and the pod is not ready until the catalog is read again. Add
under `patches`:

```yaml
  - patch: |-
      apiVersion: v1
      kind: PersistentVolumeClaim
      metadata:
        name: target-data
      $patch: delete
  - patch: |-
      apiVersion: apps/v1
      kind: Deployment
      metadata:
        name: target
      spec:
        template:
          spec:
            volumes:
              - name: data
                persistentVolumeClaim: null
                emptyDir: {}
```

## With a catalog behind a private CA

Put `ca.pem` beside the kustomization, with every certificate the service must trust: the variable
is read instead of the certificates of the image.

```yaml
configMapGenerator:
  - name: catalog-ca
    files:
      - ca.pem
```

And under `patches`:

```yaml
  - patch: |-
      apiVersion: apps/v1
      kind: Deployment
      metadata:
        name: target
      spec:
        template:
          spec:
            containers:
              - name: target
                env:
                  - name: SSL_CERT_FILE
                    value: /ca/ca.pem
                volumeMounts:
                  - name: catalog-ca
                    mountPath: /ca
                    readOnly: true
            volumes:
              - name: catalog-ca
                configMap:
                  name: catalog-ca
```

## Check it worked

In the rendered output, the image is yours, `TARGET_CATALOG_URL` is no longer
`https://backstage.example.com`, and no `Secret` appears. Then
[apply it](deploy-on-kubernetes.md#4-apply).

## What commonly goes wrong

- **The proxy of Backstage times out.** The NetworkPolicy does not match its pods: compare the two
  labels of step 1 with theirs.
- **The pod does not start and the Secret is missing.** Create it in the namespace of the overlay.

What the base sets: [Kubernetes manifests](../reference/kubernetes-manifests.md).
