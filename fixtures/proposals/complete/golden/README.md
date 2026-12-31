# Litmus package `tgt-hub-selector-97126965a5`

Exported for the environment `kind-test`. TARGET cannot tell which cluster this is applied to.

Before any command below, read which cluster `kubectl` talks to:

```sh
kubectl config current-context
```

- Proposal: `hub-selector keeps answering while one of its pods is deleted`
- Target: `component:default/hub-selector`
- Digest of the proposal: `8d8cabb09eefe596ea97b1949207c0f76e3d0096e6ef1c5bae63047a8ce9373c`
- For Litmus 3.33.0, in operator mode

TARGET records no approval. The proposal declares that an approval is required. Whether this experiment may run is for you to settle, before you start it, with whoever owns the workload and the namespace.

## What a run deletes

Nothing until you start it. Then the fault deletes one pod in each round, for 30 s with 10 s between two rounds: at most 3 rounds.

- Every pod of kind `deployment` carrying `app=hub-selector` in `shop` can be picked. This can be the pods of more than one workload: Litmus picks among all of them.
- Litmus 3.33.0 has no opt-in of the workload: any pod the selector matches, in a namespace where the service account may delete pods, can be deleted.
- The number of replicas is not known to TARGET. With one replica, "one pod" is every pod.
- A PodDisruptionBudget on the workload does not hold back a deletion by the fault: Litmus deletes through the pod API, which does not consult a budget.

The run observes, from a pod of `shop`:

- `hub-selector`: `GET` `http://hub-selector.shop.svc.cluster.local:8080/health`, expected status 200

Each is checked once before the fault: when it fails there, nothing is deleted. It is then checked until the deleted pods are running again, and a failure stops the experiment. That stop is not immediate: a pod can still be deleted after the failure.

The reading of a result assumes the deleted pod serves the probe URL. When the selector spans several workloads, a run can delete a pod that does not serve it.

## What the cluster must already have

This package holds none of these:

- the CRDs of Litmus 3.33.0, and its operator 3.33.0 watching the namespace `shop`;
- the service account `litmus-runner` in `shop`, with the permissions below;
- a registry its nodes can pull these images from, the last one at every run: `litmuschaos.docker.scarf.sh/litmuschaos/chaos-operator:3.33.0`, `litmuschaos.docker.scarf.sh/litmuschaos/chaos-runner:3.33.0`, `litmuschaos.docker.scarf.sh/litmuschaos/go-runner:3.33.0`;
- a network path from the pods of `shop` to each probe URL above.

What Litmus documents for pod deletion, all of it in the namespace `shop`. TARGET creates none of these permissions:

| API group | Resources | Verbs |
|---|---|---|
| core | pods | create, delete, get, list, patch, update, deletecollection |
| core | events | create, get, list, patch, update |
| core | configmaps | get, list |
| core | pods/log | get, list, watch |
| core | pods/exec | get, list, create |
| apps | deployments, statefulsets, replicasets, daemonsets | list, get |
| apps.openshift.io | deploymentconfigs | list, get |
| core | replicationcontrollers | get, list |
| argoproj.io | rollouts | list, get |
| batch | jobs | create, list, get, delete, deletecollection |
| litmuschaos.io | chaosengines, chaosexperiments, chaosresults | create, list, get, patch, update, delete |

## Apply

Applying does not start this experiment: its engine is written with `engineState: stop`. It does change the namespace. See first what is there:

```sh
kubectl get chaosexperiments,chaosengines -n shop
```

- Applying the first file replaces a `pod-delete` ChaosExperiment already in that namespace.
- Applying it while another engine set to `active` waits for a `pod-delete` ChaosExperiment in that namespace starts that engine.

One command for each file, in this order, from the directory of this README:

```sh
kubectl apply -n shop -f manifests/chaosexperiment-pod-delete.yaml
kubectl apply -n shop -f manifests/chaosengine.yaml
```

- The fault file, `manifests/chaosexperiment-pod-delete.yaml`, names no namespace. Applied without `-n`, it goes to the namespace of the current context and replaces a `pod-delete` ChaosExperiment there.
- The root of this package is not a GitOps source, nor a directory to apply: `package.json` is no Kubernetes resource.

## Count the pods first

TARGET did not count them. Right before you start, list the pods the selector matches:

```sh
kubectl get pods -n shop -l app=hub-selector
```

- A pod is ready when `STATUS` is `Running` and `READY` shows the same number on both sides, as in `1/1`. When the list holds the pods of more than one workload, count those that serve the probe URL.
- With fewer than two ready, do not start: the run would test the restart of one pod. Its result can read `supports` all the same, and nothing in it shows the difference.

## Start

This deletes pods:

```sh
kubectl patch chaosengine tgt-hub-selector-97126965a5-8d8cabb09eef -n shop --type merge -p '{"spec":{"engineState":"active"}}'
```

Not verified: a GitOps controller that reverts drift would turn `active` back to `stop`, and that aborts the run. Under GitOps, the start is a commit.

## Stop

```sh
kubectl patch chaosengine tgt-hub-selector-97126965a5-8d8cabb09eef -n shop --type merge -p '{"spec":{"engineState":"stop"}}'
```

The stop is not immediate either: a pod can still be deleted after it.

## Export the result

When the run has ended, and before another run of this engine, which rewrites its ChaosResult:

```sh
kubectl get chaosresult tgt-hub-selector-97126965a5-8d8cabb09eef-pod-delete -n shop -o yaml > chaosresult.yaml
kubectl get chaosengine tgt-hub-selector-97126965a5-8d8cabb09eef -n shop -o yaml > chaosengine-after.yaml
```
