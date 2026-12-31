---
title: Prepare a namespace for an experiment
description: What whoever owns a namespace installs, creates and checks before somebody applies a Litmus package of TARGET there, with the account and its permissions written out for review.
audience: users, maintainers
status: active
updated: 2026-12-31
---

# Prepare a namespace for an experiment

Get a namespace ready for a package somebody exported with TARGET: Litmus, an account that may delete
pods, the rights of the person who runs the package, and a probe URL that answers.

**TARGET creates none of this, and the package carries none of it.** TARGET opens no connection to a
cluster. You review what follows and apply it yourself, or you do not. Nothing here starts an experiment.

This page is for whoever owns the namespace. Step 1 needs an administrator of the cluster.

## Before you start

- `kubectl`, on the cluster of the experiment. Read which one it talks to before each step that writes:
  `kubectl config current-context`.
- The proposal, or the `README.md` of the package. They hold the names to put in place of those of this
  page: the namespace `shop`, the service account `litmus-runner`, the selector `app=hub-selector` and the
  probe URL.
- The agreement of whoever owns the workload. Litmus 3.33.0 does not ask the workload: **any pod of the
  namespace that the selector matches can be deleted**.

## Steps

1. Have an administrator install Litmus 3.33.0 in operator mode, unless the cluster has it. Download the
   file, check it, and read it before you apply it:

   ```sh
   curl -fsSLO https://litmuschaos.github.io/litmus/litmus-operator-v3.33.0.yaml
   echo "0e91c8b555d92ae04464813dd65f7aac2df279731670116f9a67678616a5a8d4  litmus-operator-v3.33.0.yaml" | sha256sum --check
   kubectl apply --server-side -f litmus-operator-v3.33.0.yaml
   ```

   It creates the namespace `litmus`, three CRDs, the operator, and a ClusterRole for the operator. That
   role is wide: in every namespace it deletes pods and jobs, and reads Secrets. As published, the operator
   watches every namespace. A package is written for this version only: do not put it over another.

2. Check the CRDs and the operator:

   ```sh
   kubectl get crd chaosengines.litmuschaos.io chaosexperiments.litmuschaos.io chaosresults.litmuschaos.io
   kubectl get deployment chaos-operator-ce -n litmus
   kubectl get deployment chaos-operator-ce -n litmus -o jsonpath='{.spec.template.spec.containers[0].image} watches: {.spec.template.spec.containers[0].env[?(@.name=="WATCH_NAMESPACE")].value}{"\n"}'
   ```

   The first lists three CRDs, the second a deployment with one replica ready. The third ends with
   `chaos-operator:3.33.0 watches:` and the namespaces watched; nothing after the colon means all of them.

3. Review the account of the experiment, then create it. Save this as `litmus-runner.yaml`:

   ```yaml
   apiVersion: v1
   kind: ServiceAccount
   metadata:
     name: litmus-runner
     namespace: shop
   ---
   apiVersion: rbac.authorization.k8s.io/v1
   kind: Role
   metadata:
     name: litmus-runner
     namespace: shop
   rules:
     - {apiGroups: [""], resources: [pods], verbs: [create, delete, get, list, patch, update, deletecollection]}
     - {apiGroups: [""], resources: [events], verbs: [create, get, list, patch, update]}
     - {apiGroups: [""], resources: [configmaps], verbs: [get, list]}
     - {apiGroups: [""], resources: [pods/log], verbs: [get, list, watch]}
     - {apiGroups: [""], resources: [pods/exec], verbs: [get, list, create]}
     - {apiGroups: [apps], resources: [deployments, statefulsets, replicasets, daemonsets], verbs: [list, get]}
     - {apiGroups: [apps.openshift.io], resources: [deploymentconfigs], verbs: [list, get]}
     - {apiGroups: [""], resources: [replicationcontrollers], verbs: [get, list]}
     - {apiGroups: [argoproj.io], resources: [rollouts], verbs: [list, get]}
     - {apiGroups: [batch], resources: [jobs], verbs: [create, list, get, delete, deletecollection]}
     - {apiGroups: [litmuschaos.io], resources: [chaosengines, chaosexperiments, chaosresults], verbs: [create, list, get, patch, update, delete]}
   ---
   apiVersion: rbac.authorization.k8s.io/v1
   kind: RoleBinding
   metadata:
     name: litmus-runner
     namespace: shop
   roleRef: {apiGroup: rbac.authorization.k8s.io, kind: Role, name: litmus-runner}
   subjects: [{kind: ServiceAccount, name: litmus-runner, namespace: shop}]
   ```

   The rules are the eleven that Litmus documents for a pod deletion, no more and no less, the list the
   README of the package gives. They let the account **delete any pod of the namespace**, not only those of
   the workload, and run commands in them. Refuse them if the namespace holds pods that must not be at risk.

   ```sh
   kubectl apply -f litmus-runner.yaml
   ```

4. Check the account:

   ```sh
   kubectl get serviceaccount litmus-runner -n shop
   kubectl auth can-i delete pods -n shop --as=system:serviceaccount:shop:litmus-runner
   kubectl auth can-i create jobs.batch -n shop --as=system:serviceaccount:shop:litmus-runner
   ```

   The two last answer `yes`. Asking as another account needs the right to impersonate it.

5. Give the person who runs the package the rights its commands need, if they lack them. This Role is
   what the commands of the README use, and holds no right to delete a pod directly. Save it as
   `experiment-operator.yaml`, with the user or the group of your cluster as subject:

   ```yaml
   apiVersion: rbac.authorization.k8s.io/v1
   kind: Role
   metadata:
     name: experiment-operator
     namespace: shop
   rules:
     - {apiGroups: [litmuschaos.io], resources: [chaosengines, chaosexperiments], verbs: [get, list, watch, create, patch, delete]}
     - {apiGroups: [litmuschaos.io], resources: [chaosresults], verbs: [get, list, watch, delete]}
     - {apiGroups: [""], resources: [pods], verbs: [get, list]}
     - {apiGroups: [""], resources: [pods/log], verbs: [get]}
     - {apiGroups: [batch], resources: [jobs], verbs: [get, list]}
   ---
   apiVersion: rbac.authorization.k8s.io/v1
   kind: RoleBinding
   metadata:
     name: experiment-operator
     namespace: shop
   roleRef: {apiGroup: rbac.authorization.k8s.io, kind: Role, name: experiment-operator}
   subjects: [{kind: User, name: ada@example.com, apiGroup: rbac.authorization.k8s.io}]
   ```

   ```sh
   kubectl apply -f experiment-operator.yaml
   ```

   Whoever can create an engine there can have the account of step 3 delete pods.

6. Test each probe URL from a pod of the namespace, as the experiment does. This starts a pod and removes
   it:

   ```sh
   kubectl run probe-url-test -n shop --rm -i --restart=Never --image=registry.k8s.io/e2e-test-images/agnhost:2.47 --command -- curl -s -o /dev/null -w '%{http_code}\n' --max-time 5 http://hub-selector.shop.svc.cluster.local:8080/health
   ```

   It prints the status the proposal expects, `200` here. `000` means no answer: a wrong name or port, or a
   network policy. The probe sends no header, so an endpoint that asks for credentials cannot be used.

7. Count the pods the selector matches:

   ```sh
   kubectl get pods -n shop -l app=hub-selector
   ```

   At least two must be ready, and all of one workload. With one, the run would test the restart of one pod.

8. Check that the nodes can pull the three images the README lists. The last one is pulled at every run.

## Check it worked

The API server accepts the package without storing anything. From the directory of the package:

```sh
kubectl apply --dry-run=server -n shop -f manifests/chaosexperiment-pod-delete.yaml
kubectl apply --dry-run=server -n shop -f manifests/chaosengine.yaml
```

Each line ends with `(server dry run)`. This says nothing of the account, the images or the probe URL,
which steps 4, 6 and 8 check.

## What commonly goes wrong

| What you see | Do |
|---|---|
| `no matches for kind "ChaosEngine"` | The CRDs are missing: step 1 |
| The engine is set to `active` and its status stays empty | No operator acts on the namespace: step 2, the last command |
| The status is `initialized` and no pod of the experiment appears | The service account is missing or lacks a permission, or an image cannot be pulled: `kubectl get events -n shop` |
| `forbidden` in a command of the README | The rights of step 5 |

## Undo it

Once the clean-up of the README is done, `kubectl delete -f litmus-runner.yaml` and
`kubectl delete -f experiment-operator.yaml` remove what steps 3 and 5 created. Removing Litmus itself is
for the administrator: other namespaces may use it.

What was run of this page, on 2026-12-31 on a kind cluster of this repository: the accounts of steps 3
and 5, the package applied, followed and cleaned up by a user with the rights of step 5, and the test of
step 6. It was not run on another cluster.

Next, the person who runs the package follows its `README.md`:
[Export a proposal and hand over the package](export-a-proposal.md#hand-it-over). Why there is no opt-in
of the workload: [ADR 0023](../explanation/decisions/0023-inert-export-without-owner-opt-in.md).
