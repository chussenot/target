---
title: Deploy it on a local Kubernetes cluster
description: Build the image, create a kind cluster, apply the manifests with a stand-in catalog, watch the service become ready, query it, and remove everything.
audience: users, maintainers
status: active
updated: 2026-12-31
---

# Deploy it on a local Kubernetes cluster

At the end of this lesson you will have run TARGET the way it is deployed: one pod, not root, that
reads a catalog by itself and serves the analysis.

It takes about fifteen minutes, most of them the first build of the image. The cluster runs in one
Docker container on your machine, and the last step removes it.

## Before you start

Do [Your first analysis](01-your-first-analysis.md) and
[Serve the analysis and query it](04-serve-and-query.md) first. You also need `curl`, `openssl`
and Docker, running. mise has already installed `kind` and `kubectl`. In a terminal at the root of
the repository, check that Docker answers:

```sh
docker version --format 'Docker {{.Server.Version}}'
```

```text
Docker 29.10.2
```

## 1. Build the images

Two images: `target`, and a stand-in for a Backstage catalog, made for tests, which serves the
entities of one fixture:

```sh
mise run image -- target target:smoke
mise run image -- mock-catalog target-mock-catalog:smoke
docker image inspect target:smoke --format 'target:smoke runs as user {{.Config.User}}'
```

```text
[...]
target:smoke runs as user 65532:65532
```

## 2. Create the cluster

```sh
mise run kind -- up
```

```text
[...]
node/target-control-plane condition met
```

A cluster cannot see the images of your machine: copy them into it.

```sh
mise run kind -- load target:smoke target-mock-catalog:smoke
```

```text
[...]
loaded target:smoke into target-control-plane
[...]
loaded target-mock-catalog:smoke into target-control-plane
```

## 3. Prepare the namespace

Every command that follows is for one namespace of this cluster. Write a short function for it,
then create the namespace and give the stand-in catalog its entities, those of the fixture `star`:

```sh
k() { kubectl --context kind-target --namespace target-smoke "$@"; }
k create namespace target-smoke
k create configmap mock-catalog-entities --from-file=fixtures/backstage/star/entities.yaml
```

```text
namespace/target-smoke created
configmap/mock-catalog-entities created
```

## 4. Create the Secret

The service needs two tokens: the one it reads the catalog with, and the one its callers send. No
manifest holds them. Generate both, straight into a Secret:

```sh
k create secret generic target --from-env-file=/dev/stdin <<EOF
TARGET_CATALOG_TOKEN=$(openssl rand -hex 32)
TARGET_API_TOKEN=$(openssl rand -hex 32)
EOF
```

```text
secret/target created
```

## 5. Apply the manifests

`deploy/smoke` is the manifests of `deploy/kubernetes`, with the settings of this test on top:

```sh
k apply --kustomize deploy/smoke
k wait --for=jsonpath='{.status.phase}'=Running pod --selector app.kubernetes.io/name=target --timeout=180s
k get pods
```

```text
service/mock-catalog created
service/target created
persistentvolumeclaim/target-data created
deployment.apps/mock-catalog created
deployment.apps/target created
networkpolicy.networking.k8s.io/target created
pod/target-64578d567f-s8mbd condition met
NAME                      READY   STATUS    RESTARTS   AGE
target-64578d567f-s8mbd   0/1     Running   0          5s
```

The pod runs, and is not ready: `0/1`.

## 6. Ask why it is not ready

Forward a port of your machine to the service, then ask it:

```sh
k port-forward service/target 8792:8080 > /dev/null &
forward_pid=$!
sleep 3
curl -s -w '%{http_code}\n' http://127.0.0.1:8792/healthz
curl -s -w '%{http_code}\n' http://127.0.0.1:8792/readyz
```

```text
{"status":"ok"}200
{"status":"not ready"}503
```

The process is healthy, but it has no snapshot: its volume is empty, and no catalog answers yet.
Kubernetes sends no request to a pod in this state.

## 7. Start the catalog

```sh
k scale deployment mock-catalog --replicas=1
k wait --for=condition=Ready pod --selector app.kubernetes.io/name=target --timeout=180s
curl -s -w '%{http_code}\n' http://127.0.0.1:8792/readyz
```

```text
deployment.apps/mock-catalog scaled
pod/target-64578d567f-s8mbd condition met
{"status":"ready"}200
```

The service kept trying, read the catalog as soon as it answered, and became ready by itself. Its
log has the ingest:

```sh
k logs deployment/target | jq -c 'select(.outcome == "promoted") | {message, outcome, entities}'
```

```json
{"message":"refresh","outcome":"promoted","entities":14}
```

## 8. Query the service in the cluster

Read the API token back from the Secret, and ask for the first target:

```sh
token="$(k get secret target --output jsonpath='{.data.TARGET_API_TOKEN}' | base64 -d)"
curl -s --header @- "http://127.0.0.1:8792/api/v1/targets?limit=1" <<< "Authorization: Bearer $token" \
  | jq -c '.data.targets[0] | {ref, blastRadius: .blastRadius.count, qualifier: .blastRadius.qualifier}'
```

```json
{"ref":"resource:default/h","blastRadius":5,"qualifier":"upper bound over declared dependencies"}
```

`h` is the centre of the fixture `star`: the service analysed the catalog it read in the cluster.

## 9. Restart the pod without a catalog

Stop the catalog, then replace the pod:

```sh
kill "$forward_pid"
k scale deployment mock-catalog --replicas=0
k rollout restart deployment/target
k rollout status deployment/target --timeout=180s
```

```text
[...]
deployment "target" successfully rolled out
```

The new pod is ready although no catalog answers. It found the snapshot on its volume:

```sh
k logs deployment/target | jq -c 'select(.message | startswith("serving")) | {message, nodes}'
```

```json
{"message":"serving the latest stored snapshot","nodes":14}
```

## 10. Remove everything

Delete the cluster, and the two images:

```sh
unset token
mise run kind -- down
docker image rm target:smoke target-mock-catalog:smoke > /dev/null
kind get clusters
```

```text
[...]
No kind clusters found.
```

The next lesson has files of its own. Remove the snapshots and the dossier of the course too:

```sh
rm -r "$HOME/target-tutorial"
rm -f "$HOME/db-dossier.md"
```

## What you have

- the deployment of TARGET seen from an empty volume to a restart;
- the two facts to remember about it: it is ready once it holds a snapshot, and it writes only to
  its volume.

## Where to go next

- [From a label to an attached result](07-from-a-label-to-a-result.md): the last lesson, on files only.
- [Deploy on Kubernetes](../how-to/deploy-on-kubernetes.md): your own cluster, with an overlay, your
  Secret, and what is known before you deploy.
- [Write a kustomize overlay](../how-to/write-a-kustomize-overlay.md): what `deploy/smoke` is an
  example of.
- [Take the data gate](../how-to/take-the-data-gate.md): the first run on your own catalog.
- [Development harness](../reference/harness.md): `mise run smoke`, which does this lesson as a test.
- [Architecture](../explanation/architecture.md#9-deployment): why one replica, and one volume.
