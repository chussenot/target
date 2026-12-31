---
title: Development harness
description: The pinned tools, the mise tasks, the CI workflows, the cloud session hook, the kind cluster, the image, the Backstage test application and every test that is not in check.
audience: contributors
status: active
updated: 2026-12-31
---

# Development harness

Adapted from the harness of [a2p](https://github.com/chussenot/a2p), same owner. What was
taken, adapted and left is listed at the end.

## Tools

`mise install` installs everything from `mise.lock`; `mise run check` is the whole local CI.

The versions are in [`mise.toml`](../../mise.toml), and nowhere else on this page.

| Tool | For |
|---|---|
| Rust, through rustup, pinned in [`rust-toolchain.toml`](../../rust-toolchain.toml) | the product |
| Node, Yarn | OpenSpec; the workspace of `backstage/` and `plugins/` |
| OpenSpec | the specifications |
| Beads (`bd`) | the work queue |
| cargo-deny | advisories, licences, banned crates and sources (`deny.toml`) |
| Cocogitto (`cog`) | the commit gate, releases |
| shellcheck | `lint-scripts` |
| kind, kubectl | the deployment smoke test, the Litmus harness |
| jq | the scripts |
| uv | MkDocs with the theme pinned as `MKDOCS_MATERIAL`, for `docs-build` and `docs-serve`; and the YAML parser of `check-docs` |

Pinned, never `latest`. `[settings] locked = true` makes mise install from `mise.lock` and
nothing else: each download is a recorded URL with its checksum.

The mise version is written in `mise.toml`, the session hook and the workflows;
`scripts/pins_test.sh` fails when they disagree. `mise run outdated` lists what has a newer
release. The steps of a bump: [Bump a pinned tool](../how-to/bump-a-pinned-tool.md).

A release is `cog bump`. Before it commits, it runs `scripts/set_version.sh <version>`, which
writes the version into `Cargo.toml`, `Cargo.lock`, the golden files, the image tag and the
pages that print it, then `mise run check`: the binary built at a tag prints the version of
the tag. The hand-written proposals of `fixtures/proposals` and the recordings of the plugin
keep the version they were made at.

## Tasks

| Task | Does | In CI |
|---|---|---|
| `check` | every gate below, serially | |
| `commits-check` | every commit since `main` is a conventional commit | `ci` (pull requests) |
| `check-docs` | `scripts/check-docs.sh`: every Markdown file has front matter that is valid YAML, with `title` and `description` as plain strings, and every page of `docs/` and the README an `audience`; the parser comes through uv, from PyPI the first time; every page of `docs/` is in one of the four Diátaxis sections; `nav` in `mkdocs.yml` and the files agree, both ways | `ci`, `docs` |
| `docs-build` | the strict MkDocs build into `site/`: a dead link, a stale anchor or a `nav` entry without a page fails; needs PyPI the first time, for the theme; not part of `check` | `docs` |
| `docs-serve` | the site on `127.0.0.1:8000`, with live reload | |
| `lint-scripts` | shellcheck on `scripts/` and `.claude/hooks/`, then `pins_test.sh`, `crate-deps_test.sh`, the self-test of `crate-deps.sh`, `vendor_test.sh`, which recomputes the SHA-256 of the files of Litmus carried in `crates/target-litmus/vendor/`, `litmus_test.sh`, against stand-ins for kind, docker and kubectl: the refusals of `scripts/litmus.sh` and `scripts/litmus_run.sh`, and that the full run removes its cluster when it fails or is interrupted; `demo_proposals_test.sh`, the lines and the exit status of `scripts/demo_proposals.sh`; and `count_workload_hints_test.sh`, the refusal of a snapshot without annotations | `ci` |
| `openspec-check` | `openspec validate --all --strict`: every spec and open change | `ci` |
| `rust` | `scripts/crate-deps.sh`: which crate of TARGET each crate may depend on, in any kind of dependency ([ADR 0018](../explanation/decisions/0018-contract-and-adapter-crates.md)); then `cargo fmt --check`, clippy with `-D warnings`, tests, `cargo deny check` | `ci` |
| `backstage` | the Yarn workspace: install from `yarn.lock`, then `plugin` and `plugin-backend`, then types, lint and build of `backstage/`, which installs the frontend plugin | `ci` |
| `plugin` | `plugins/backstage-plugin-target`: its generated types equal what `openapi/target.openapi.json` gives, then types, lint and component tests; needs the install of `backstage` | `ci`, through `backstage` |
| `plugin-backend` | `plugins/backstage-plugin-target-backend`: the same comparison of its own generated types, then types, lint, tests against a loopback stand-in for the service, and build; needs the install of `backstage` | `ci`, through `backstage` |
| `plugin-types` | writes the types of both plugins from `openapi/target.openapi.json`; `plugin` and `plugin-backend` only compare; not part of `check` | |
| `backstage-start` | serve the test Backstage on `127.0.0.1:7007` | |
| `live-test` | `scripts/live_test.sh`: `target ingest` and `target coverage` against the test Backstage, which it starts and stops; not part of `check` | `ci`, in the `backstage` job |
| `e2e` | `scripts/e2e.sh`: Chromium drives the plugin in the test Backstage, through its proxy, against a real `target serve` on fixtures; it starts and stops everything; not part of `check` | `ci`, in the `backstage` job |
| `mcp-test` | `scripts/mcp_test.sh`: a standard MCP client calls the tools for agents through the test Backstage, against a real `target serve`; it starts and stops everything; not part of `check` | `ci`, in the `backstage` job |
| `kind -- up \| load IMAGE... \| down` | the kind cluster | |
| `image` | `scripts/image.sh`: builds the container image of `target` from the `Dockerfile`, as `target:<version>`; needs Docker; not part of `check` | |
| `smoke` | `scripts/smoke.sh`: builds the image, deploys `deploy/kubernetes` on the kind cluster with a stand-in catalog, and checks `/readyz`, an authenticated route, a restart on the same volume, the optional proposals directory mounted read-only and that nothing is written outside the data directory; it starts the cluster when there is none and removes what it made; needs Docker; not part of `check` | |
| `litmus` | `scripts/litmus.sh`, test only: `mise run litmus -- up` creates the kind cluster `target-litmus` and installs the pinned Litmus on it, `down` deletes it ([below](#litmus-on-a-cluster-of-its-own)); needs Docker; not part of `check` | |
| `litmus-run` | `scripts/litmus_run.sh`, test only: creates that cluster, runs an exported package on it three times, attaches the results and deletes the cluster ([below](#full-run-of-a-package)); needs Docker; about six minutes; not part of `check` | |
| `outdated` | pinned tools with a newer release | `tools` (weekly) |
| `fixtures` | every directory of `fixtures/` against its `expected.json` and the rules of `fixtures/README.md` (the same test runs in `rust`), then the analysis expectations against their test oracle, `scripts/oracle.py`, which needs the `python3` of the machine | `ci`, the oracle included; `check` runs the test, through `rust`, and not the oracle |
| `openapi` | writes `openapi/target.openapi.json`, the committed copy of the OpenAPI document, from the handlers of `target serve`; `rust` only compares the two and fails when they differ (`crates/target-cli/tests/serve_openapi.rs`); not part of `check` | |
| `schema` | writes `schemas/resilience-experiment-proposal.schema.json`, the committed JSON Schema of an [experiment proposal](experiment-proposals.md), from the types of the contract; `rust` only compares the two and fails when they differ (`crates/target-proposal/tests/schema.rs`); not part of `check` | |
| `install` | `cargo install --locked --path crates/target-cli`: builds `target` in release and copies it into Cargo's bin directory (`~/.cargo/bin`, or `$CARGO_INSTALL_ROOT/bin`), over an installed copy; not part of `check` | |
| `bench` | builds in release, generates `generated-large` (10,000 entities, 40,000 declared relations; `fixtures/README.md`) and prints the wall time, the peak memory and the output size of `ingest`, `coverage`, `targets` on one thread and on all, one `dossier`, one `whatif` with and without betweenness, and `diff`; the steps of the snapshot load and the parts of the analysis; the time to ready, the request latencies (median, 95th percentile) and the resident memory of `target serve`; then all of it but `diff` again on `generated-dense`, one large cycle; one line per measure (`crates/target-cli/examples/bench.rs`). The recorded run is `docs/explanation/studies/performance-baseline.md`; not part of `check`, and no threshold | |
| `demo` | `scripts/demo.sh`: builds `target`, runs ingest, coverage, targets, dossier, what-if and diff on fixtures read from their files, checks each exit status and output, and prints one line per acceptance point of brief §15; then starts `target serve` and the test Backstage with tokens made for the run, checks the proxy, prints the URL and waits for Ctrl-C. `mise run demo -- --no-serve` (or `DEMO_NO_SERVE=1`) stops before the service: under a second after the build, no Node, no port. It stops what it started on every exit and writes in a temporary directory only, build directories apart. The service part needs `mise run backstage` done once; not part of `check` | `ci.yml`, with `--no-serve` |
| `demo-proposals` | `scripts/demo_proposals.sh`: the eleven acceptance points of the change brief §14 on fixtures, one line each; points 10 and 11 on request ([below](#demo-of-the-experiment-proposals)); not part of `check` | `ci.yml`, points 1 to 9 |
| `hints-count` | `scripts/count-workload-hints.py`, a research script of the change brief ([experiment proposals](../explanation/brief-experiment-proposals.md), §12 Phase 1): on one snapshot of a data directory, counts the labelled targets whose catalog entity declares the Kubernetes annotations, per label and kind, and prints counts only; it runs the installed `target targets` for the labels, reads `raw` of the snapshot file for the annotations and writes nothing; needs `target` on the path and the `python3` of the machine; arguments after `--` go to the script: [Count the workload hints](../how-to/count-workload-hints.md); not part of `check` | |

`CARGO_TARGET_DIR` points outside the repository (`~/.cache/target-tool/cargo`) when
commands run through mise: worktrees share one build directory, and no `target/` directory
appears in the tree.

## Workflows

| Workflow | Runs |
|---|---|
| `ci.yml` | `check-docs`, `lint-scripts`, `openspec-check`, `rust`, `fixtures`, `demo -- --no-serve`, `demo-proposals`, `backstage` (the gates of both plugins and the build of the test application) then `live-test`, then Chromium for the pinned Playwright and `e2e`, then `mcp-test`; on pull requests, `cog check` on every commit |
| `docs.yml` | `check-docs` and `docs-build` on every pull request; on `main`, the site to GitHub Pages, and only when Pages is enabled ([Write documentation](../how-to/write-documentation.md#publishing)) |
| `tools.yml` | weekly: keeps one issue open listing outdated pins |
| `dependabot.yml` | weekly pull requests for the pinned action SHAs |

`mise run smoke` and `mise run litmus-run` are in no workflow: they were run in a cloud session only, and nothing here shows
that `scripts/kind.sh` and the image build behave the same on a GitHub runner ([R30](../explanation/risks.md)).
Neither is `mise run bench`, nor the full-size test of `generated-large`
(`cargo test --release -p target-cli --test generated_large -- --ignored`): `rust` runs its
checks at 2,000 entities.

Actions are pinned by commit SHA. There is no automatic merge: the review gates of the brief
(§12.2) are on.

## Commits and pull requests

- Conventional commits. `cog check` rejects a pull request with a commit it cannot parse.
- **No `Co-Authored-By` trailer** and no other attribution line for an AI tool.
  `.claude/settings.json` sets the attribution to empty.
- Pull requests follow `.github/pull_request_template.md`: Why, What, Decisions taken,
  Checked, Not checked.

## Cloud sessions

`.claude/hooks/session-start.sh` runs at the start of a Claude Code cloud session and only
there. It installs the pinned mise (checked against its sha256) and the pinned tools,
bootstraps the beads database once the repository has one, probes the hosts the work needs,
and starts the Docker daemon. With `TARGET_KIND=up` in the environment's variables it also
starts the kind cluster.

## Containers and the kind cluster

| Command | Does |
|---|---|
| `mise run kind -- up` | starts the cluster `target`, context `kind-target`, in about 40 s |
| `mise run kind -- load IMAGE...` | pulls on the host when the image is not there, and copies it into the node |
| `mise run kind -- down` | removes the cluster |

- `scripts/kind.yaml` has two settings without which no cluster starts on a cloud machine
  (cgroup v1, and `oom_score_adj`).
- A node has no outbound network in a cloud session, so a pod cannot pull: `load` the image
  first, and give it a version tag or `imagePullPolicy: IfNotPresent`.
- Do not use `kind load docker-image`: it fails with Docker's containerd image store.
- Give containers `--memory`. The machine has 4 cores and 16 GB without swap.
- `KIND_CLUSTER=name` selects another cluster.

The deployment smoke test needs the cluster, and so does the lesson
[Deploy it on a local Kubernetes cluster](../tutorials/06-deploy-on-a-local-cluster.md).

### The image

| Command | Builds |
|---|---|
| `mise run image` | `target:<version of the workspace>` |
| `mise run image -- target NAME:TAG` | the same, under another name |
| `mise run image -- mock-catalog NAME:TAG` | the stand-in catalog, for tests only |

The `Dockerfile` has two stages. The first builds the binary with the official Rust image of
the version of `rust-toolchain.toml`, on Alpine, pinned by digest (`scripts/pins_test.sh`
fails when the two versions differ): the target there is musl, so the binary is linked
statically. The second starts from nothing and holds three things: the binary, the CA bundle
of the first stage, with which the certificate of the catalog is verified, and an empty
`/data` owned by the user the image runs as, `65532`. The image is 19.9 MB, 5.8 MB
compressed.

A build takes about four minutes when no layer is cached. Why the binary is built inside it:
[Architecture](../explanation/architecture.md#9-deployment) §9.

- Behind the proxy of a cloud session, cargo inside the build needs the proxy, the network of
  the host and the CA of the proxy. `scripts/image.sh` passes them when `HTTPS_PROXY` is set:
  the proxy as a build argument Docker keeps out of the image, the CA (`CARGO_HTTP_CAINFO`, or
  `IMAGE_CA_BUNDLE`) as a build secret. Neither is in a layer. Elsewhere it is a plain
  `docker build`.
- A catalog behind a private CA: mount its bundle and name it in `SSL_CERT_FILE`.
- The binary is linked against musl and is slower than the one `mise run bench` measures:
  [performance baseline](../explanation/studies/performance-baseline.md#the-image), and
  [R26](../explanation/risks.md).
- The stand-in catalog is the mock catalog of the
  integration tests as a program (`crates/target-cli/examples/mock_catalog.rs`).
  The same program, with `--page-size 3`, is the paginated catalog of point 1 of
  `mise run demo`.

### The manifests

`deploy/kubernetes`, setting by setting: [Kubernetes manifests](kubernetes-manifests.md).

### Deployment smoke test

To run it: [Run the integration tests](../how-to/run-the-integration-tests.md#smoke-test).

`scripts/smoke.sh` is the only test that runs the image, and the only one that runs the
service in Kubernetes. It is not part of `mise run check`: it needs the Docker daemon. It
builds the two images, starts the cluster when there is none, copies the images into the node
and applies `deploy/smoke` to the namespace `target-smoke`: the manifests of
`deploy/kubernetes` unchanged, plus a stand-in catalog, the image tags, the stand-in as
`TARGET_CATALOG_URL` and a refresh every two seconds. The Secret is made by the script, with
two tokens generated for the run, given to `kubectl` on its standard input and never printed.
Once these manifests are checked, it applies `deploy/smoke-proposals`: the same, plus the optional
[proposals directory](kubernetes-manifests.md#the-proposals-directory), a ConfigMap made from
`fixtures/directories/stored`, and the environment `kind-test` allowed.

The service gets its snapshot as it does in production, by reading a catalog: the stand-in is
the mock catalog of the integration tests, serving `fixtures/backstage/star` from a ConfigMap. The volume
is not seeded.

One line per check. The scenarios are those of spec `http-api`, "Single read-only container" and,
for the proposals directory, "Directory mounted read-only":

| Check | Shows |
|---|---|
| The image holds one binary and the CA bundle, runs as `65532`, and ingests `fixtures/backstage/star` under `docker run --read-only` | the image, before any cluster; the snapshot id the next checks expect |
| One process, not root, no capability, no new privilege, `/` mounted read-only and `/data` read-write | what the manifests promise, read on the node from `/proc/<pid>` of the service |
| Empty volume, no catalog yet: `/healthz` 200, `/readyz` 503, the API 401 without the token and 503 with it | "Empty volume, then restart", before the first ingest |
| The stand-in catalog starts: `/readyz` 200, the readiness probe passes, `/api/v1/targets` answers the `star` snapshot | the same scenario: `/readyz` goes from `503` to `200` |
| The catalog stopped and the pod deleted: the new pod, on the same volume, answers `/readyz` 200 and the same `snapshot.id`, read from the volume | the same scenario: the restart |
| Every file the container sees outside `/data`, `/proc` and `/sys`, listed from the node with size, time and digest before the first ingest and after an ingest, a refresh and one request to every route of the OpenAPI document: the two listings are equal, and `/data` holds files | "Nothing written outside the data directory": every file created or changed lies under the data directory |
| The same listings, equal too, on a second pod of the same image and arguments whose root filesystem is writable; no refusal in the log | the same scenario: no write to the root filesystem was attempted and refused. A refused write leaves nothing to list; on a writable root it would have left a file or changed a directory |
| `/api/v1/proposals` answers an empty list that says no directory is configured, and the draft route answers | the manifests as they are, without a proposals directory |
| `/proposals` is mounted read-only; a write in it, tried from the node as root, gives "Read-only file system"; the Deployment has one container and no service account | "Directory mounted read-only": the pod cannot write in the directory, and the mount brings nothing else |
| The two stored proposals and the unreadable file are listed, the package of `complete` has the bytes of its golden one, its two results are served; eleven requests for proposals, packages, results and a draft get the same answers from a second pod that has the same files in a directory it may write to | the same scenario: every answer is the one given with a writable mount |
| The listing of every file outside `/data`, `/proposals` included, is the same before and after one request to every route, in both pods; no refusal in the log | the same scenario: no write to the directory was attempted and refused |
| The tokens occur in no pod log, no output of the run and no file of the data directory; no manifest declares a Secret | the tokens are neither logged nor stored nor committed |

Requests go through `kubectl port-forward` to the pod, on a local port kubectl chooses.

It removes what it made on every exit, failure and interrupt included: the port-forwards by
their process ids, the namespace, its two images and its copy of the proposals directory from the
node, and the cluster when it
created it; a node it found stopped is stopped again. The two images stay in Docker on the
machine, as build products. `SMOKE_KEEP=1` keeps the namespace, the cluster and the temporary
directory with the logs; the test refuses to run while the namespace of a kept run exists.
`SMOKE_TIMEOUT` (seconds, default 180) bounds each wait.

It does not cover: how long a change of the ConfigMap takes to reach the pod, a proposals
directory from another volume, whether the NetworkPolicy is enforced (the cluster has no pod to connect
from, and requests through a port-forward are not subject to it), a catalog over HTTPS, a
volume other than the local-path volume of kind, a node of another architecture, and a write
the service would attempt and undo without changing the time of a directory.

### Litmus on a cluster of its own

`scripts/litmus.sh` installs Litmus 3.33.0 in operator mode on a kind cluster that serves
nothing else. It is a test harness: TARGET installs, applies and starts nothing
([ADR 0017](../explanation/decisions/0017-litmus-resources-as-files.md)), and no part of it is in the binary, the image or a package.

| Command | Does |
|---|---|
| `mise run litmus -- up` | creates the cluster `target-litmus` when there is none, or starts it again when it is stopped, then `install`; about two minutes when the images are on the host |
| `mise run litmus -- install` | the three CRDs, the operator, the `pod-delete` fault, the workload and the service account, on that cluster |
| `mise run litmus -- fault` | prints the fault file as the harness applies it |
| `mise run litmus -- dry-run` | submits both manifests of every golden package under `fixtures/proposals/` as a server-side dry run, under strict validation; nothing is stored |
| `scripts/litmus.sh kubeconfig` | checks the cluster and prints the path of its kubeconfig: the first line of any script that works on it |
| `mise run litmus -- down` | deletes the cluster, its kubeconfig and the image names it added |

- **Which cluster.** The kubeconfig is a file of the harness, under
  `~/.cache/target-tool/litmus/`, never `~/.kube/config`. Every `kubectl` command names that file
  and the context `kind-target-litmus`, so the current context is neither read nor changed. The
  id of the node container is recorded at creation: a command refuses, before it sends
  anything, when the cluster does not exist or is another one of the same name.
- **What it installs.** The two files of `crates/target-litmus/vendor/3.33.0/`, with
  `imagePullPolicy: Always` turned into `IfNotPresent` in the copy that is applied: the node has
  no network. The images are pulled on the host by digest and copied in, about 620 MB. The
  vendored files stay as published.
- **The workload** is `hub-selector` in the namespace `shop`, two replicas that answer
  `/health` on port 8080, the names of the proposal fixture `complete`. `up` ends by asking for
  that address from inside the cluster.
- **The service account** `litmus-runner` has the eleven rules the fault publishes, all
  namespaced; the script fails when its Role and the fault file differ.

The runs of [Litmus confirmations](../explanation/studies/litmus-confirmations.md) use it.
Remove the cluster when you are done: it holds about 3 GB of disk.

#### Full run of a package

```bash
mise run litmus-run                    # -- --output DIR keeps the files of the three runs
```

`scripts/litmus_run.sh` creates the cluster above, runs on it the package `target` exports for
`fixtures/proposals/complete.yaml`, attaches what Litmus wrote, and deletes the cluster. About six
minutes. Status of the package: exported, run once on kind; not yet run by the operator.

| Run | Must | Recorded |
|---|---|---|
| Two replicas | the engine applied has no status and starts nothing; once active, a pod is deleted, the verdict is `Pass` and the result reads `supports` | |
| One replica, the package applied again | the engine applied has no status or `stopped`, and starts nothing; once active, the pod is deleted and the result attaches | its reading, whatever it is |
| The engine of the second run started again, the Service of the workload with no pod behind it | the precondition fails, no pod is deleted, the result reads `inconclusive`, and `status.history.targets` no longer names what the second run deleted | the counters, which add up over the runs of one engine |

What it observed: [Litmus confirmations](../explanation/studies/litmus-confirmations.md#the-full-run).

- **The harness executes, the product does not.** Every `kubectl` command that applies, counts the
  pods, starts, follows the log, reads the status, exports or cleans up is read from the `README.md` of the package and run as written, on the kubeconfig and the
  context of the harness. `target` runs with an empty environment and in a network namespace with no
  route: the script first checks that the API server answers itself, and that a request from where `target`
  runs is refused.
- **Cleaned up as the README says**, after the first run and at the end: no engine, result,
  experiment, job or pod of the package is left, and the pods of the workload are the same. Of the third run,
  `experiment.log` holds the failed precondition. None of the three is an abort, which deletes the pod with
  its log.
- **One change on the cluster.** The fault file of the package says `imagePullPolicy: Always`, and the
  node has no network. After the apply, the script sets the field to `IfNotPresent` on the
  ChaosExperiment of the cluster, and checks that nothing else differs from the file. The package is not
  changed.
- **Its own cluster only.** It refuses to start when `target-litmus` exists, that of
  `mise run litmus -- up` included. It deletes its cluster when it succeeds, fails or is interrupted.
  A signal sent to the script alone is acted on when the command in progress ends.

`LITMUS_RUN_TIMEOUT` (seconds, default 300) bounds each wait. `unshare --net` needs root or user
namespaces.

## Demo of the experiment proposals

```bash
mise run demo-proposals                         # points 1 to 9: files alone, some seconds after the build
mise run demo-proposals -- --plugin --kind      # points 10 and 11 too
```

The eleven acceptance points of the [change brief](../explanation/brief-experiment-proposals.md#14-acceptance),
on fixtures. The summary has one line per point: `ok`, `FAIL` or `not run`. A point that fails does not stop
the others, and makes the exit status 1. A point that was not asked for is `not run`, never `ok`.

| Points | Need | Run |
|---|---|---|
| 1 to 9 | cargo and jq | `target` on files; the CRD validation of `crates/target-litmus/tests/crd.rs`; the rule between the crates (`scripts/crate-deps.sh`) and the dependency tree of the adapter, every platform and feature |
| 10, `--plugin` | `mise run backstage` done once, Chromium, the two ports of the [browser test](#end-to-end-browser-test) | the component tests of the Experiments section, then `mise run e2e`. It requires, by name, `controls.test.tsx` and the browser test "Controls of the section" |
| 11, `--kind` | Docker | `mise run litmus-run` |

`DEMO_KEEP=1` keeps the temporary directory.

## Backstage test application

`backstage/` is a Backstage app for developing TARGET, on the release of
[`backstage/backstage.json`](../../backstage/backstage.json). It is not a Backstage to
deploy. It installs the plugin of `plugins/backstage-plugin-target`: `packages/app` names it
in its dependencies and `app.packages: all` finds it there.

The repository root is the Yarn workspace: `package.json`, `yarn.lock` and `.yarnrc.yml` are
there, with `backstage/` and `plugins/*` as its members, so that one install serves both and
the application and the plugin resolve one copy of React and of every Backstage package. The
plugin could not be a member of a workspace rooted in `backstage/`: it is outside that
directory. `backstage/` stays the root the Backstage CLI works from for the application (its
`app-config.yaml`, `backstage.json` and `tsconfig.json`).

```bash
TARGET_CATALOG_TOKEN=local-dev-token mise run backstage-start
```

- Backend plugins: app, auth with the guest provider, catalog, proxy, the MCP Actions backend and the
  backend plugin of `plugins/backstage-plugin-target-backend`. SQLite in memory.
- The focused MCP server `target` is at `/api/mcp-actions/v1/target`. `app-config.yaml` gives no token to
  an agent. `app-config.agents.yaml`, which only `mise run mcp-test` loads, adds a static one from the
  environment, restricted to `mcp-actions` and `target`.
- The backend plugin takes the same `TARGET_URL` and `TARGET_API_TOKEN` as the proxy. Without the
  second the application starts, with a value the service refuses.
- Frontend plugins: the catalog, Catalog Graph (`@backstage/plugin-catalog-graph`), which the links of a dossier and of the explorer lead to, and
  the plugin of this repository.
- `backstage/catalog/` is a 15-entity example catalog: two systems in one domain, a
  `library` component, a database shared by both systems, one dangling `dependsOn`, one API
  with two providers.
- The static token is restricted to `catalog.entity.read`, as
  [ADR 0004](../explanation/decisions/0004-catalog-access.md) requires. The backend refuses to start without it.
- The proxy endpoint `/target` is configured as in brief §4.3, towards `TARGET_URL`
  (default `http://127.0.0.1:8080`). The token it adds is `TARGET_API_TOKEN` of the
  backend's environment: it is in no file, and the browser never receives it.

To see the plugin in it, against `target serve` on a fixture:
[Run the plugin in a browser](../how-to/run-the-plugin-in-a-browser.md).
`scripts/record_plugin_responses.sh` records the answers the component tests of the plugin
replay.

### Live test

To run it: [Run the integration tests](../how-to/run-the-integration-tests.md#live-test).

`scripts/live_test.sh` is the only test that runs `target` against a real catalog backend;
every other test uses a mock catalog or files. It is not part of `mise run check`: it needs
the Node dependencies installed and `backstage/` built, and port 7007 free. In CI it is
a step of the `backstage` job, after the build.

It builds the `target` binary, starts the backend with `yarn start` and a token generated
for the run, waits until the catalog holds every entity of `backstage/catalog/` and has
stopped changing, and prints one line per check:

| Check | Proves |
|---|---|
| Two ingests print one snapshot id; the second says `already stored` | Idempotent ingestion against a live backend (risk R24) |
| The backend is restarted, the entities get new uids, a third ingest prints the same id; the data directory holds one snapshot | `uid`, `etag` and the other volatile fields are outside the id |
| `target coverage --format json` against the catalog files: entities by kind, the three `Location` entities counted and not ingested, `money-lib` excluded as a `library`, the dangling `dependsOn` to `legacy-mailer`, `payments-api` with two declared providers | The coverage report states what the catalog declares. The expected values are computed from `backstage/catalog/*.yaml` and `app-config.yaml` by `scripts/live_test_expected.js`, not copied from a run |
| Without `TARGET_CATALOG_TOKEN`, and with a token the backend refuses (`401`): exit status 1, the cause on standard error, no snapshot | Authentication failures against the real API |
| The token occurs in no output of any run and in no file of the data directories | The token is neither logged nor stored |

The backend it started is stopped on every exit, and its files are in a temporary directory
removed at the end; `LIVE_TEST_KEEP=1` keeps it, with the backend's log and the output of
every `target` run. `LIVE_TEST_START_TIMEOUT` (seconds, default 240) bounds one start of the
backend. The test refuses to run when something already listens on `127.0.0.1:7007`.

It does not cover: a PostgreSQL-backed catalog, a catalog that changes during the ingest,
rate limiting, pagination over more than one page (the example catalog has 18 entities).
The mock-catalog tests of `crates/target-cli/tests/` cover the last three, and `mise run demo`
ingests a fixture from the mock catalog three entities to a page. No real catalog API of more
than one page was ever read.

### End-to-end test of the tools for agents

To run it: [Run the integration tests](../how-to/run-the-integration-tests.md#agent-tools-test).

`scripts/mcp_test.sh` checks the backend plugin as an agent reaches it: the client of the MCP SDK
(`@modelcontextprotocol/sdk`, a development dependency of the root `package.json`, pinned exactly), the
MCP Actions backend, the plugin and `target serve` are all real. The tests are in `mcp-test/`, run by
the test runner of Node, and named after the scenarios of the spec `agent-tools`:

| Test | Shows |
|---|---|
| Discovery by a standard client | the tools listed, each declared read-only |
| Anonymous call | no token, or an unknown one: 401, and no request to the service |
| Token of an agent | the tool gives the answer of the service; the catalog answers 403 to the same token |
| Nothing served beside the instance | no route of the service or of the plugin answers an MCP `initialize` |
| Allowed user, Two callers | the guest, signed in, reads the snapshot served, and the same dossier as the token of an agent |
| From a list to a proposal | six calls on `workload-hints`, all on one snapshot, the last a draft or a refusal with its reason |
| Stored proposal `complete`, served alone | the three tools on proposals equal their routes |
| Stored proposal over the budget | an error with the size and the route, and nothing of the proposal |
| A service without a proposals directory | the lists are empty, and the answer says why |
| Token without the plugin | a token restricted to `mcp-actions` alone sees no tool, and a call sends no request |
| Snapshot gone | the error names `get-snapshot`, and not the address of the service |
| Pinned across a refresh | the nine tools that take a snapshot still answer from the first one once the catalog has changed |
| Next page | following the cursors of `list-targets` gives every target of `star` once, in the order of the route |
| Unknown entity | the error says that the entity is not in the snapshot |
| Component of an excluded type | on `real-catalog`: three tools refuse a library and name the cause, two take it |
| Values longer than a request | fifty long edge ids: the error says to give fewer values |
| More unread files than the service lists | 3,000 files: the answer gives no total it does not know, and keeps the file that says how many are not listed |
| Parity on fixtures | the ten tools on `shared-database`, `bridge` and `cycle`: every value at its place in the route, every total of a cut list the one of the route |
| Neighbourhood and path on linear-chain and bridge | both equal their route, in each direction, and a path is found one way only |
| List the service shortened, in an answer the budget lowered | on `real-catalog`: a dossier halved from 10 to 5 that still gives 93 dependents, the coverage with the exact total of a cut list, a page of 25 rows |
| Long path | on `real-catalog`: the 15 nodes and the 14 edges |
| Largest hubs of a real catalog | the ten tools on the first three targets by fan-in, fan-out, blast radius and exposure |
| Long list | the removal of the target with the highest fan-in gives the exact number of its direct dependents |
| The ten questions of the change brief | each answered on `real-catalog` in one or two calls |

That a user without the permission is refused on every registered action is in the unit tests of the plugin
(`src/plugin.test.ts`): permissions are off in the test application, where every user may read.

Every answer is checked to be under the 30,000 characters.

The backend listens on `127.0.0.1:7017` (`MCP_BACKEND_PORT`), `target serve` on `127.0.0.1:8797`
(`MCP_TARGET_PORT`) and the mock catalog on a port the system gives: it runs beside `mise run e2e`.
The tokens are generated for the run and are in no file; the script checks that no log and no data
directory holds one, and that no process is left.

### End-to-end browser test

To run it: [Run the integration tests](../how-to/run-the-integration-tests.md#browser-test).

`scripts/e2e.sh` is the only test that runs the plugin in a browser, and the only one in which
the browser, the Backstage proxy and `target serve` are all real: the component tests of the
plugin replay recorded answers. It is not part of `mise run check`: it needs a browser, the
Node dependencies installed, and `127.0.0.1:7007` and `127.0.0.1:8792` free
(`E2E_TARGET_PORT` changes the second). In CI it is a step of the `backstage` job, after the
live test.

The browser is Chromium, driven by Playwright (`@playwright/test`, pinned exactly in the root
`package.json`; the tests are in `e2e/`).

The script type-checks the tests, builds the `target` binary and the application (so the
browser never runs an older plugin than the one in the tree), ingests five catalogs into a
temporary directory, and starts the backend with tokens generated for the run: they are in the
environment of the processes that need them, in no file, and never printed. The tests start
and stop `target serve` themselves, without a trace, a video or a screenshot.

| Catalog | Served for |
|---|---|
| `fixtures/backstage/shared-database` | both views, the dossier, the what-if, the explorer |
| the same with one more entity | the snapshot a refresh would bring |
| 200 generated entities (`fixtures/README.md`) | more targets than a page: the cursor |
| `fixtures/backstage/workload-hints`, with a copy of `fixtures/directories/stored` as the proposals directory and `kind-test` allowed | the Experiments section |
| `backstage/catalog`, read from the backend as `target ingest` reads it | the links from a dossier to Catalog Graph and to the catalog, whose pages exist for these entities only |

One line per test, each named after the scenarios of spec `topology-visualization` it shows:

| Test | Shows |
|---|---|
| Entry opens the Targets view; Exclusions stated; Table | The navigation entry, the snapshot id, its ingestion time and the excluded types with their counts, the rows in the order of the API, "Potential SPOF" and "upper bound over declared dependencies" |
| Sorting is delegated to the API | A column header asks the API for that order, on the pinned snapshot, and the rows are shown in the order answered |
| Facet by kind | The facet goes to the API, the active facet is shown, the row of the shared database keeps its values, clearing restores the list |
| Blast radius label; What-if | The dossier of the selected target and a what-if, both asked of the table's snapshot; nothing is modified |
| From dossier to explorer; Expanding a node; Node details | The explorer centred on the same target and snapshot, the canvas and its text form with the entities and edges the API returned, a selected entity, its expansion added to what is drawn |
| Explorer has its own address; No entity chosen; Start from search | The overview and no neighbourhood request until an entity is chosen by search or by the address |
| Requests go through the proxy | Every TARGET request of both views is a GET to `/api/proxy/target/` that succeeds |
| Link from the dossier panel | Catalog Graph opens rooted at the entity (`@backstage/plugin-catalog-graph` is installed in the application for this) |
| Service down; Retry succeeds | With `target serve` stopped: "TARGET is unavailable", a retry, no table. Started again, the retry loads the view |
| Unauthorized | With `target serve` asking for a token the proxy does not send: `401`, "Access was refused" in both views |
| Snapshot no longer held | A second page, then `410` for the cursor, and `404` for an expansion, once the service serves another snapshot: "The data was refreshed", nothing of the two snapshots shown together, and a reload on the current one |
| Section for a labelled hub; Complete proposal with results; Supporting result | The draft with its sources and what blocks an export, a stored proposal with its three facts, two results in blocks of their own, and the label still "Potential SPOF" in the panel and in the table |
| Preview of the complete proposal; Download of a file | The four files as text, then saved from the browser: the text and the bytes are those of `fixtures/proposals/complete/golden` |
| Refusal shown with its reason | A target whose label gives no draft: the reason, no error, nothing to press |
| Controls of the section; The service saw GET only | Every control the section shows is activated once; the link to the how-to is followed up to the navigation, which is held back; the log of the service holds every route of the section, by GET alone |

Every test also ends with the same three checks on everything its browser sent and received:
the TARGET token is in no request, no response, no console message and no page; the browser
called the address of the application and no other, so never the service itself; every TARGET
request was a GET to the proxy endpoint with the user's Backstage credential. After the tests
the script reads the logs: `target serve` and the proxy saw GET only, a log without a request
fails, and neither token is in a log or a data directory. It also compares the proposals
directory with what it was before the first test: the names, the times and the bytes.

The service loses a snapshot here by being started again on another data directory, not by
two refreshes: a refresh needs a catalog that changes twice under the test. The refresh
itself, and a pinned view that survives one, are held by `crates/target-cli/tests/serve_refresh.rs`
and by the component tests of the plugin.

Every process the script or the tests start is stopped on every exit, failure and interrupt
included; the script then checks that none is left and that both ports are free, and fails
otherwise. Its files are in a temporary directory removed at the end; `E2E_KEEP=1` keeps it,
with the logs of the backend, of every `target serve` and of Playwright. Arguments after `--`
go to `playwright test`: `mise run e2e -- --grep Unauthorized`.

It does not cover: path highlighting, the direction and class filters, the grouping toggle,
truncation on a hub, the removal limit of a what-if, the Markdown form of a dossier, API text
rendered as text, a sign-in other than the guest's, a browser other than Chromium, and a
refresh while a view is open. The component tests of the plugin cover all but the last three.

## From a2p: taken, adapted, left

| | Items |
|---|---|
| Taken | the Diátaxis sections, MkDocs with its hooks and `docs.yml`, the docs-curator agent, locked mise pins, `scripts/kind.sh`, `scripts/kind.yaml`, pull request template, Cocogitto hooks and changelog template, `commits-check`, `pins_test.sh`, `outdated.sh` with `tools.yml`, Dependabot for actions |
| Adapted | session hook (no pact, recount or Ponytail), `ci.yml` (Rust gates), `check-docs.sh` (every Markdown file of the repository, not only `docs/` and the README; `status` and `updated` kept beside `audience`), shared build directory (Cargo instead of Go), Backstage test application (no a2p plugin; proxy and example catalog added) |
| Left | `scripts/platform.sh` and `platform/` (Argo CD, Crossplane, GitLab, runner, Terraform, database), automatic merge, "decide, do not ask", `docs-build` inside `check`, the resource sampler and `trim.sh` |
| Later | pact and recount if Stage E runs several agents |

## Plan and work items

- `openspec/specs/` holds one spec per capability, the baseline. `openspec/changes/experiment-proposals/`
  is the active change: its proposal, its design, `tasks.md`, which is the plan, and under
  `specs/` one delta spec per capability it adds or modifies. `openspec/changes/archive/2026-12-30-target-mvp/`
  holds the same for the MVP, archived. `mise run openspec-check` validates the baseline and the
  active change strictly and is part of `mise run check`.
- `.beads/` holds the work queue: one epic per slice, one bead per task, numbered like the
  plan with a prefix per change: `tgt-xp-2.5` is task 2.5 of `experiment-proposals`, `tgt-2.5`
  task 2.5 of the MVP, closed like its 48 siblings. `scripts/beads-from-tasks.py <change>` built
  them, with the prefix, the blockers and the order of the slices listed per change in that
  script. `.beads/issues.jsonl` is the committed export; the database itself is not committed,
  and the session hook rebuilds it with `bd bootstrap`.
- `bd init` also writes instruction files for other coding tools (`AGENTS.md`, `.codex/`,
  `.cursor/`, `.agents/`). They were removed: this repository keeps one instruction file,
  `CLAUDE.md`.
- Git hooks come from `.beads/hooks/` (`core.hooksPath`); they keep the export in step with commits.
