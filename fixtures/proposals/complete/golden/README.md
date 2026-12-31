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

How to prepare and check each of them, for whoever owns the namespace: <https://chussenot.github.io/target/how-to/prepare-a-namespace-for-an-experiment/>.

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

This deletes pods. Have the two commands of the next section ready: they are run during the run.

```sh
kubectl patch chaosengine tgt-hub-selector-97126965a5-8d8cabb09eef -n shop --type merge -p '{"spec":{"engineState":"active"}}'
```

Not verified: a GitOps controller that reverts drift would turn `active` back to `stop`, and that aborts the run. Under GitOps, the start is a commit.

## Follow the run

When a probe that watches the hypothesis fails, or somebody stops the run, it is aborted: the pod of the experiment is deleted, and its log with it. That log alone shows whether the failure came before or after the first deletion. Write it to a file while the run goes on.

Right after the start, list the pod of the experiment. Repeat until its `STATUS` is `Running`, some seconds, or longer while its image is pulled:

```sh
kubectl get pods -n shop -l target.internal/proposal-id=tgt-hub-selector-97126965a5,target.internal/proposal-digest=8d8cabb09eef
```

Then at once, and leave it until it ends by itself, with the experiment. Started late, it still writes the log from its first line, as long as the pod is there:

```sh
kubectl logs -n shop -l target.internal/proposal-id=tgt-hub-selector-97126965a5,target.internal/proposal-digest=8d8cabb09eef --tail=-1 --timestamps -f > experiment.log
```

Then read the status of the engine and the verdict, and repeat until the run has ended:

```sh
kubectl get chaosengine tgt-hub-selector-97126965a5-8d8cabb09eef -n shop -o jsonpath='{.status.engineStatus} {.status.experiments[0].verdict}{"\n"}'
```

The run has ended when it prints `completed` or `stopped` followed by a verdict other than `Awaited`.

When nothing starts:

- Still an empty line a minute after the start: no operator of Litmus acts on `shop`. It does not run, or it watches another namespace.
- `initialized` and no pod of the experiment: the service account is missing or lacks a permission above, or an image cannot be pulled.
- An apply command refused with `no matches for kind`: the CRDs of Litmus are missing.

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

## Send it back

Give `chaosresult.yaml`, `chaosengine-after.yaml` and `experiment.log` to whoever handed you this package, with the number of ready pods you counted. They hold names and addresses of the cluster. The first two are attached to the proposal this package was made from, `tgt-hub-selector-97126965a5`, with `target result attach <proposal-file> --from chaosresult.yaml --engine chaosengine-after.yaml`. The log is attached to nothing: keep it with them, to read a failed probe.

## Clean up

Delete nothing before the export: the ChaosResult goes with the clean-up. A run leaves in `shop` the engine, the pod of its runner, the job and the pod of the experiment unless the run was aborted, the ChaosResult and the ChaosExperiment. The operator removes the runner, the job and the pod when the engine is deleted:

```sh
kubectl delete chaosengine tgt-hub-selector-97126965a5-8d8cabb09eef -n shop
kubectl delete chaosresult tgt-hub-selector-97126965a5-8d8cabb09eef-pod-delete -n shop
```

This then lists nothing:

```sh
kubectl get jobs,pods -n shop -l target.internal/proposal-id=tgt-hub-selector-97126965a5,target.internal/proposal-digest=8d8cabb09eef
```

The ChaosExperiment `pod-delete` is not of this package alone: it may serve other engines of `shop`. See which are left:

```sh
kubectl get chaosengines -n shop
```

Only when there is none, and nobody else uses it:

```sh
kubectl delete chaosexperiment pod-delete -n shop
```
