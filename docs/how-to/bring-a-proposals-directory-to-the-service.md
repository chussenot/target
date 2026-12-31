---
title: Bring a proposals directory to the service
description: Choose how the reviewed proposals and results reach target serve on Kubernetes, mount them read-only, and know how large and how old they can be.
audience: users, maintainers
status: active
updated: 2026-12-31
---

# Bring a proposals directory to the service

Let the service answer the stored proposals and their results, read from a directory it never writes in.
It is optional: without one, the service answers everything else, drafts included.

## Choose the way

TARGET reads a directory and does not fill it. Three ways, in the order to consider them:

| | Way | Price |
|---|---|---|
| 1 | **A ConfigMap, written by the pipeline of the repository that keeps the proposals.** The default | 1 MiB in all. The pipeline needs the right to write that one object in the namespace |
| 2 | A volume filled outside the cluster | a procedure somebody must own: nothing says that the volume stopped following the repository |
| 3 | A git-sync container beside the service, on a volume they share | a second image to pin and patch, a credential that reads the repository in the pod, and egress to the git host |

**Take the ConfigMap unless your pipeline may not write in the namespace, or the directory outgrows
1 MiB.** Then take the volume, when somebody already runs one; and git-sync when nobody does and a read
credential in the pod is acceptable. The first two put no new container and no credential in the pod.

## Before you start

- An overlay on the base, and the service deployed with it:
  [Write a kustomize overlay](write-a-kustomize-overlay.md). The commands use its layout, `base/` and
  `mine/`, and its namespace, `target`.
- A directory of proposals, `proposals` below:
  [Complete a draft and store it](complete-a-draft-and-store-it.md). Its files lie directly in it:
  subdirectories are not read.
- The agreement that **every signed-in Backstage user sees every stored proposal**: namespaces,
  selectors, in-cluster addresses and service account names.

## Mount the ConfigMap

1. Add the component of the base to `mine/kustomization.yaml`, beside `resources`:

   ```yaml
   components:
     - ../base/proposals
   ```

   It mounts the ConfigMap `target-proposals` read-only and sets `TARGET_PROPOSALS_DIR`
   ([what it adds](../reference/kubernetes-manifests.md#the-proposals-directory)).

2. To serve the package of a complete proposal too, allow its environment. Add this under `patches`:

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
                     - name: TARGET_ALLOWED_ENVIRONMENTS
                       value: kind-test
   ```

   Without it, a package is refused with `environment-not-allowed`. No request can add one.

3. Write the ConfigMap from the directory:

   ```sh
   kubectl create configmap target-proposals --from-file=proposals --dry-run=client --output=yaml |
     kubectl apply --server-side --namespace target --filename -
   ```

   Keep `--server-side`: without it `kubectl` copies the object in an annotation, and refuses beyond
   256 KiB.

4. Apply the overlay. The pod is replaced once:

   ```sh
   kubectl apply --kustomize mine
   kubectl --namespace target rollout status deployment/target
   ```

5. Put the command of step 3 in the pipeline of the repository, on the branch where proposals are merged.
   The object exists now, so the pipeline needs one right, `patch` on it:

   ```sh
   kubectl --namespace target create role target-proposals --verb=patch --resource=configmaps --resource-name=target-proposals
   ```

   Bind that role to the identity of the pipeline. The service itself keeps no permission and no token.

From then on a merge is seen without a restart. A file removed from the directory leaves the ConfigMap
too.

## Mount a volume instead

The claim `target-proposals` is yours to create and to fill. Keep the component, and replace the source
of its volume. Add this under `patches` of your overlay:

```yaml
  - patch: |-
      apiVersion: apps/v1
      kind: Deployment
      metadata:
        name: target
      spec:
        template:
          spec:
            volumes:
              - name: proposals
                configMap: null
                persistentVolumeClaim:
                  claimName: target-proposals
```

The files must be readable by the user 65532. The service reads the directory at each request, so copy a
file under a name that ends in neither `.yaml` nor `.json`, then rename it: until then it is not looked at.

This was run on kind, with a claim filled by a pod. No other storage was tried.

## Run git-sync instead

git-sync was not run here, and there is no manifest for it: the container, its credential and its egress are
yours. What the service asks of it was run, with a link moved by hand:

- mount the whole shared volume in the container of the service, read-only and without `subPath`: a
  `subPath` stays on the version it found at the start;
- set `TARGET_PROPOSALS_DIR` to the path of the proposals through the link git-sync moves, such as
  `/proposals/current/proposals`. The service follows it at each request.

## Know the limits

| Limit | What it means |
|---|---|
| size of a ConfigMap | 1,048,576 bytes for all its files; a larger one is refused, and the one before stays. A completed draft of the fixtures is 4.6 kB and a result 1.2 kB: about 180 proposals with one result each |
| what the service reads | the first 1,000 files, each of at most 262,144 bytes and 16 MiB in all, in the order of their names; the others are listed as unread. The whole directory is read at each request |
| links | a ConfigMap makes each file a link to a file of the same mount: that is read. A link that leads out of the directory is not, and is listed |
| age | the kubelet brings a change of a ConfigMap to the pod after a delay: 28 to 65 seconds over five changes on kind. A volume is as old as its last filling. **The service cannot tell how old the files are**, and shows no time |
| one id, one file | two files with one id are both set aside: one directory holds one version of a proposal, for one environment |

## Check it worked

```sh
kubectl --namespace target port-forward service/target 8792:8080 > /dev/null &
forward_pid=$!
sleep 3
token="$(kubectl --namespace target get secret target --output jsonpath='{.data.TARGET_API_TOKEN}' | base64 -d)"
curl -s --header @- http://127.0.0.1:8792/api/v1/proposals <<< "Authorization: Bearer $token" |
  jq '.data | {proposals: [.proposals[].file], unread: [.unread[].file], duplicates, noDirectory}'
kill "$forward_pid"
```

```json
{
  "proposals": [
    "hub-selector.yaml"
  ],
  "unread": [],
  "duplicates": [],
  "noDirectory": null
}
```

Every proposal you stored is in one of the three lists.

## What commonly goes wrong

| What you see | Do |
|---|---|
| `noDirectory` holds a sentence | `TARGET_PROPOSALS_DIR` is not set: the component is not in the overlay you applied |
| the lists are empty | The ConfigMap does not exist, has another name, or is in another namespace: the pod starts without it. Create it: no restart is needed |
| `Too long: may not be more than 262144 bytes` | Give `--server-side` to `kubectl apply` |
| `Too long: may not be more than 1048576 bytes` | The directory outgrew a ConfigMap: take the volume |
| a file is under `unread` | Its `reasons` say why: `target proposal validate` says the same on your machine |
| the answer is `500` | The directory cannot be read: the log says why. With a volume, check that the user 65532 may read it |

Without Kubernetes, give the directory to [`target serve`](../reference/cli.md#target-serve) with
`--proposals-dir`. What each route answers: [HTTP API](../reference/http-api.md#stored-proposals). Why the
service only reads, and the three ways priced:
[ADR 0020](../explanation/decisions/0020-proposals-are-files.md).
