---
title: Workload hints and downloads
description: Questions 13 and 14 of the change brief, and a check of its §5.7. What the Kubernetes annotations mean on Backstage 1.58.0 and the rule that reads them, what a snapshot keeps of them in `raw`, and how a package is downloaded through the proxy over GET.
audience: contributors
status: complete
updated: 2026-12-30
---

# Workload hints and downloads

## Question

[Change brief](../brief-experiment-proposals.md) §13, questions 13 and 14, and its §5.7.

1. What do Backstage's Kubernetes annotations mean on the pinned version, and which rule turns
   each into a selector or a namespace?
2. Does a snapshot keep them in `raw`, outside `content` and the id, and how old can they be?
3. How can the proxy and the plugin serve a YAML or an archive download over `GET`?

## Method

- Read the published packages of the Kubernetes plugin at the versions of release 1.58.0. The
  test application does not install it, so the npm tarballs were unpacked in a scratch directory.
- Ran `KubernetesFanOutHandler` and `SingleTenantServiceLocator` from those tarballs with a
  recording fetcher, over eleven annotation combinations (`k8s-rule-check.cjs`).
- Ran `target ingest --from-file` on three variants of a four-entity catalog carrying the
  annotations, and read the snapshot files with `jq` (`run.sh`).
- Read the installed proxy router and HTTP auth service. Ran that router against a stub upstream
  serving a YAML, a JSON and a 10 KiB binary body (`proxy-check.cjs`).

Code: `spikes/workload-hints-and-downloads/`.

## Evidence

Versions. Backstage **1.58.0** (`backstage/backstage.json`; manifest
`versions.backstage.io/v1/releases/1.58.0/manifest.json`): `plugin-kubernetes-backend` **0.22.0**,
`plugin-kubernetes-common` **0.10.0**, `plugin-kubernetes-node` 0.4.11, `plugin-kubernetes` 0.12.26,
`plugin-proxy-backend` **0.6.21**, `backend-defaults` 0.20.0, `plugin-catalog` 2.2.0.
`http-proxy-middleware` 2.0.12, Node 26.15.1. `target` built from commit `36f978a` (it reports
0.1.0; the tag is `v0.2.0`). Documentation:
[Kubernetes configuration at v1.58.0](https://github.com/backstage/backstage/blob/v1.58.0/docs/features/kubernetes/configuration.md).

**The annotations (run).** Four are read from an entity, all in
`kubernetes-backend/src/service/KubernetesFanOutHandler.ts` and
`service-locator/SingleTenantServiceLocator.ts`. `kubernetes-node` reads none. The
`kubernetes.io/*` annotations belong to cluster Resources, not to workloads.

| Annotations on the entity `checkout` | Label selector sent | Namespace | Clusters (`singleTenant`) |
|---|---|---|---|
| none | `backstage.io/kubernetes-id=checkout` | all | all |
| `kubernetes-id: checkout-svc` | `backstage.io/kubernetes-id=checkout-svc` | all | all |
| id and `kubernetes-namespace: shop` | same | `shop` | all |
| `kubernetes-label-selector: app=basket,tier in (web,api)` | that text, unchanged | all | all |
| id and selector | the selector; the id is ignored | all | all |
| id and an empty selector | from the id | all | all |
| an empty id | `backstage.io/kubernetes-id=checkout` | all | all |
| an empty namespace | from the id | all | all |
| id and `kubernetes-cluster: prd-eu` | from the id | all | `prd-eu` only |
| a cluster name Backstage does not configure | no request | | none |

- The code is `annotation || default`: an empty string counts as absent.
- The backend uses `metadata.name` when there is no id. The frontend (read) shows the
  Kubernetes tab only when the id or the selector annotation exists.
- One selector is sent for thirteen object types, among them pods, services, deployments,
  statefulsets, daemonsets and cronjobs. Nothing names a workload kind.
- Without the namespace annotation the request has no namespace segment: every namespace of the
  cluster. It is never `default`, and never the catalog namespace of the entity.
- `kubernetes-cluster` is read by the `singleTenant` locator only. `multiTenant` returns every
  cluster and `catalogRelation` reads `dependsOn` relations to cluster Resources (read).
- The selector is URL-encoded and otherwise passed as written, set-based forms included.

**The snapshot (run).** After `ingest` of `entities-v1.yaml`:

| Observation | Result |
|---|---|
| `raw["component:default/checkout"].metadata.annotations` | all four annotations, values intact |
| the word `kubernetes` in `content` | absent |
| re-ingest with one annotation and the `etag` changed (v2) | same id, file byte-identical, `raw` still says `shop` where the catalog says `shop-v2` |
| re-ingest with a title added to another entity (v3) | new id; its `raw` says `shop-v2` |
| the fourteen fixtures of `fixtures/backstage/` | no annotation at all; `star` and `real-catalog` ingested: 0 of 14 and 0 of 6,524 raw entities have `metadata.annotations` |

Read: `Snapshot::new` hashes `content` only; the store drops `raw` when the id exists;
`scripts/anonymise.py` rebuilds `metadata` as name and namespace alone; a canonical graph file
gives an empty `raw`; a catalog ingest fetches whole entities for the ingested kinds. Not run: an
ingest from a live catalog whose entities carry these annotations.

**The proxy (run, with a stand-in auth service).**

| Through the proxy, `GET` with a bearer token | Result |
|---|---|
| YAML, JSON and binary bodies | byte-identical, `Content-Type` and `Content-Length` kept |
| `Content-Disposition`, `ETag`, `X-Request-Id`, `X-Content-Type-Options` | removed |
| the same with `allowedHeaders: ['Content-Disposition']` on the endpoint | `Content-Disposition` kept |
| no `Authorization` header, a `backstage-auth` cookie | 401 |

Read: the response allow-list is a fixed set of eleven header names plus `allowedHeaders`. The
proxy asks for credentials without `allowLimitedAccess`, so the auth service never reads the
cookie. `plugin-catalog` 2.2.0 downloads its export with `fetch`, a `Blob` and an `<a download>`.
The plugin already reads a text body through `fetchApi` (`getDossierMarkdown`) and holds no
download code. `Cargo.lock` has no `tar`, `zip` or `flate2`. Not run: a download in a browser,
and a binary body through the whole backend with its compression middleware.

## Answer

**13.** The selector is the `kubernetes-label-selector` annotation when it is not empty, else
`backstage.io/kubernetes-id=<kubernetes-id>`. The namespace is the `kubernetes-namespace`
annotation, and nothing when it is absent. The selector is the query Backstage sends, not a fact
about the cluster: it matches pods only if their owner put the label on the pod template. The
workload kind, the environment and the probe address are not derivable. A cluster name can be
declared, but it names an entry of one Backstage's configuration and binds in one locator mode.

**5.7.** Confirmed. `raw` keeps each ingested entity whole, minus `spec.definition`, outside
`content` and the id. "Older than the catalog" means: a hint that is added, changed or removed is
not seen until a model field of some entity changes and a new snapshot is written. Until then
every ingest reports success and moves `last-seen`. No fixture can test hints today.

**14.** Every option needs `fetchApi` and a `Blob`: a plain link sends no token and gets 401.

| Option | Through the proxy | Deterministic | New dependency | Preview and download are one body |
|---|---|---|---|---|
| (a) YAML text, `Blob` in the plugin | yes | yes | none | yes, for one file |
| (b) one JSON document listing the files | yes | yes, canonical JSON | none for one download per file; a zip library for an archive in the browser | yes |
| (c) tar or zip from the service | yes, byte-identical | only with fixed times, owners, modes and order | a Rust archive crate | no: the plugin cannot show an archive without unpacking it |

Recommended: **(b)** for the package, **(a)** for one proposal as `format=yaml`.

## Confidence

High for the annotation rule and for `raw` (run on the pinned code). High for the proxy's header
and body handling (run); medium for the 401 on a cookie, which rests on reading the auth service
and on the earlier [plugin study](backstage-plugin.md). Unknown: how many real entities carry
the annotations, and whether their pods carry the label; the operator's count answers the first.

## Effect on the design

**The rule.** Read from `metadata.annotations` of the raw entity. Empty means absent. A value is
copied as written, with its annotation key as evidence.

| Field | Condition | Value | Source | Rule id |
|---|---|---|---|---|
| selector | `backstage.io/kubernetes-label-selector` not empty | the annotation text | `declared` | `backstage-kubernetes/label-selector` |
| selector | else `backstage.io/kubernetes-id` not empty | `backstage.io/kubernetes-id=<value>` | `declared` | `backstage-kubernetes/id` |
| selector | else | `backstage.io/kubernetes-id=<metadata.name>`, as a suggestion | `inferred`, blocks | `backstage-kubernetes/entity-name` |
| namespace | `backstage.io/kubernetes-namespace` not empty | the annotation text | `declared` | `backstage-kubernetes/namespace` |
| namespace | else | none; never `default`, never the catalog namespace | `missing` | |
| environment | always | none; `backstage.io/kubernetes-cluster` is shown as evidence only | `missing` | `backstage-kubernetes/cluster-not-environment` |
| workload kind, probe address | always | none | `missing` | |

- When both selector annotations exist, the resolution says the id was ignored.
- A declared selector that is not a list of `key=value` pairs stays `declared`. Whether the
  adapter can express it is the Litmus study's question; if not, the export refuses with
  "unsupported parameter". A value that is not a valid selector is `missing`, with the reason.
- The package README should say that the selector is the one Backstage lists objects with, and
  that it selects pods only if they carry the label.

**Contradictions with the change brief.**

- §4.3 says the cluster is never in the catalog. `backstage.io/kubernetes-cluster` can name one.
  Recommendation: keep the environment `supplied`, and show the annotation as evidence.
- §4.3 gives "from the entity name" as an inference. It is also what the Backstage backend does.
  Recommendation: keep it `inferred`; the frontend itself requires an annotation.
- §5.7 holds, with limits the ADR should state. A snapshot id does not identify the hints: two
  data directories can hold the same id with different `raw`. Origin drift (§5.4) recomputed on
  the served snapshot cannot see a hint that changed. A snapshot made from a canonical graph has
  no hints. Verdict: read hints from `raw` in this iteration, copy the values into the proposal
  as §5.7 says, and print the first-ingest time of the snapshot beside them. Promotion to
  `content` remains a gate decision; the count from the operator should inform it.
- §11 needs new fixtures: no existing one carries an annotation, and the fixture rules keep
  annotations out of the shape fixtures.

**Downloads.** `GET /api/v1/proposal/package` returns one JSON document: proposal id and digest,
versions, and the files with their names, hashes and text. The plugin previews those files and
saves each with a `Blob`, naming it from the document. The directory or archive is what
`target proposal export -o` writes. The proxy configuration does not change, and the file name
never depends on `Content-Disposition`. A package is a function of a proposal and not of a
snapshot, so the response envelope of the architecture page needs an exception for it.
