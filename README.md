---
title: TARGET
description: Backstage topology and structural resilience intelligence. What TARGET is and is not, how to run it, deploy it and take the data gate, and where the documentation is.
status: active
updated: 2026-12-30
---

# TARGET

Where should we look first when we investigate resilience?

A Backstage Software Catalog already declares which component depends on what, which API it
consumes and who provides it. Nobody reads those declarations as one graph. TARGET does: it
turns the catalog into a typed dependency graph, ranks the components, APIs, resources and
dependency edges that are structurally important, and explains each one in a **dossier**: why
it stands out, what its loss could affect, which surfaces could be probed, who to involve, and
what the catalog cannot tell.

Dossiers are inputs for people and for other tools: architecture reviews, game days, fire
drills, experiments run elsewhere. TARGET describes and prioritizes. It never executes
anything.

It is one binary, `target`: commands that read a snapshot of the catalog, and `target serve`,
the same analysis over a read-only HTTP API, shown in Backstage by a frontend plugin.

## How to read what it says

The analysis is only as good as what the catalog declares, and the words of every output say so.

- **Declared.** Everything comes from the catalog. A dependency nobody declared is in no list
  and in no count.
- **Upper bound.** Every declared dependency is read as required: the catalog cannot say
  "either of these", nor tell a hard dependency from a soft one. A blast radius is therefore an
  upper bound over declared dependencies, and every output that shows one says so. Two
  declared chains from A to D are two ways the loss of D reaches A, and nothing else.
- **Potential SPOF.** A single catalog entity that many things require, across systems or
  owners. Replicas, failover and regions are invisible to the catalog: every dossier lists
  "Runtime redundancy" among its unknowns.
- **No score.** Each ranking dimension has its own column; the default order is by blast
  radius. No number combines them.
- `partOf` and `ownedBy` are attributes. They group and they name who to ask; they never
  create a path.
- Components of type `library` are excluded from the dependency projection by default, and
  every output states what was excluded. A chain that passes through one is kept.
- API operations are listed in a dossier as surfaces to probe. They have the position of their
  API and are not ranked against each other.
- The same snapshot, tool version and configuration give byte-identical output.

The rules are brief [§3](docs/explanation/brief.md) and the [ADRs](docs/explanation/decisions/).

## What it is not

- **One source.** The Backstage Software Catalog API, read-only, and nothing else. No runtime
  source: Tsuga, OpenTelemetry, AWS, GCP and Kubernetes are designed for, through the canonical
  graph of a snapshot, and not built.
- **No Datadog**, in any form.
- **No failure injection**, no experiment orchestration, no change to any infrastructure, and
  no integration with Toxiproxy, Chaos Mesh or LitmusChaos. TARGET may describe what could be
  probed and computes hypothetical removals in memory (`target whatif`). That is the whole of
  its relationship with chaos engineering.
- **Not in the MVP:** a database, per-user permissions, write endpoints, notifications, trend
  dashboards, multi-tenancy. TARGET reads the catalog with a service token, so every signed-in
  Backstage user sees the whole graph ([ADR 0008](docs/explanation/decisions/0008-service-token-visibility.md)).
- **Not validated on real data.** Everything here was built and measured on fixtures, generated
  catalogs and the example catalog of the test application. Nothing was ever run against a real
  catalog: that is [the data gate](#the-data-gate), and it is open. No source shows that
  structural metrics on declared data predict the impact of real incidents
  ([risks](docs/explanation/risks.md), R1 and R2).

## Quick start

Needs [mise](https://mise.jdx.dev) and rustup; every other tool is pinned in `mise.toml` and
installed from `mise.lock`.

```sh
mise install                  # the pinned tools
mise run check                # the whole local CI: docs, scripts, specs, Rust, plugin, test application
mise run demo -- --no-serve   # the acceptance points of brief §15 on fixtures, a few seconds after the build
mise run demo                 # the same, then the service and the plugin in Backstage until Ctrl-C
```

`mise run demo` needs no credential and no catalog: it reads the fixtures of this repository,
from their files and, page by page, from a mock catalog it starts and stops. With the service
it starts `target serve` and the Backstage test application, checks the proxy between them
and prints the address of the two views, <http://localhost:7007/target>; it needs
`mise run check` or `mise run backstage` done once, for the Node dependencies. It draws no
view itself: `mise run e2e` drives the two views in Chromium. What each of its eleven lines
shows, and every command by hand, slice by slice: [docs/how-to/run-the-demo.md](docs/how-to/run-the-demo.md).

## The commands

```sh
cargo build --release -p target-cli
export PATH="$(cargo metadata --format-version 1 | jq -r .target_directory)/release:$PATH"
export TARGET_DATA_DIR="$(mktemp -d)"
target ingest --from-file fixtures/shared-database
target targets
target dossier resource:default/db --format md
```

| Command | Does |
|---|---|
| `target ingest` | reads a catalog (`--catalog-url`) or files (`--from-file`) and stores one snapshot; an unchanged catalog gives the same snapshot id |
| `target coverage` | how completely the snapshot declares its entities and their dependencies: the first thing to read on a new catalog |
| `target targets` | every Component, API and Resource with its blast radius, exposure, fan-in, fan-out, depth and betweenness, its labels and their evidence |
| `target dossier <entity-ref>` | the dossier of one target |
| `target whatif --remove <entity-ref>` | what the declared graph loses without some nodes or edges; the snapshot is never changed |
| `target diff <snapshot-a> <snapshot-b>` | the records added, removed and changed between two snapshots |
| `target serve` | the read-only HTTP API |
| `target completions <bash\|zsh\|fish>` | the completion script of every command, option and listed value, for one shell |

`coverage`, `targets`, `dossier` and `whatif` take `--snapshot <id|latest|path>`; they and
`diff` take `--format table|json|md`; every command takes `--help`, and every command but
`completions` takes `--data-dir`. The JSON a command prints is the document the HTTP API serves.

Shell completion is generated from the command line itself, so it matches the installed
version. `target completions --help` gives the install path for each shell:

```sh
target completions bash > ~/.local/share/bash-completion/completions/target
target completions zsh > "${fpath[1]}/_target"
target completions fish > ~/.config/fish/completions/target.fish
```

## The service and the plugin

`target serve` answers `GET` only. `/healthz` and `/readyz` need no token; everything under
`/api/v1` needs the bearer token of `TARGET_API_TOKEN`, and without a token the service listens
on loopback only. With a catalog URL it reads the catalog again on an interval and keeps the
previous snapshot when a refresh fails, reads nothing, or collapses. The contract is
[openapi/target.openapi.json](openapi/target.openapi.json), generated from the handlers and
checked against them by `mise run check`.

[plugins/backstage-plugin-target](plugins/backstage-plugin-target/README.md) is a frontend
plugin for the new frontend system of Backstage 1.58, with two views: **Targets** (the ranked
table with facets, the dossier of the selected target, a what-if from it) and the **Topology
Explorer** (the neighbourhood of one entity, expanded on demand, never the whole catalog). It
calls the service through the Backstage proxy, with `GET` only, and never holds the TARGET
token. Its README has the proxy configuration. The package is private to this repository and
is published to no registry.

`mise run e2e` drives both views in Chromium through the proxy against a real `target serve`.

## Deployment

One container on Kubernetes, one replica.

```sh
mise run image    # target:0.1.0 from the Dockerfile: one static binary on no base image; needs Docker
mise run smoke    # the image and deploy/kubernetes on a kind cluster, checked and removed; needs Docker
```

[deploy/kubernetes](deploy/kubernetes) is a kustomize base: a Deployment (not root, read-only
root filesystem, `/data` the only writable path), a Service, a PersistentVolumeClaim for the
snapshot history and a NetworkPolicy. An overlay of yours sets the namespace, the image, the
catalog URL and the label of your Backstage pods; the Secret `target`, with the keys
`TARGET_CATALOG_TOKEN` and `TARGET_API_TOKEN`, is in no manifest and comes from your secret
store. Without a volume the history is lost at a restart and the current snapshot is read
again from the catalog. Details: [docs/reference/harness.md](docs/reference/harness.md), "The image" and "The
manifests", and [architecture](docs/explanation/architecture.md) §9.

Known before you deploy ([risks](docs/explanation/risks.md), R22 and R26 to R33):

- The image is built here and pushed nowhere, and the smoke test runs in no CI workflow.
- The binary of the image is linked against musl and measured about twice as slow as the one
  the performance baseline measured. What to do about it is an open decision.
- The NetworkPolicy is applied by the smoke test; whether a cluster enforces it was not tested.
  The proxy reaches the service over plain HTTP.
- The memory limit of 1 Gi is room left, not a measured bound: the service was not measured
  during a refresh.

## The data gate

The one step that needs you and your catalog (bead `tgt-1.12`). In a sparsely filled catalog
a ranking reflects which teams maintain their descriptors, not the architecture: the coverage
report is how you find out, before anyone acts on a target.

1. Create a static token in your Backstage backend, restricted to `catalog.entity.read`.
2. Run, from a machine that reaches the backend, with the token in the environment and never
   on the command line:

   ```sh
   export TARGET_CATALOG_TOKEN=...
   target ingest --catalog-url https://backstage.example.com --data-dir ./target-data
   target coverage --data-dir ./target-data --format md > coverage.md
   ```

   Both commands only read the catalog. The token is never printed and never stored.
3. Read `coverage.md` and share it if you want the thresholds reviewed against it. It holds
   entity names and owners: treat it as internal.
4. Look at how many targets carry each label before anyone reads a label as a finding:

   ```sh
   target targets --data-dir ./target-data --format md | sed -n '/^## Labels/,/^## /p'
   ```

   The default thresholds were never set against a real catalog. On the generated catalog of
   10,000 entities they label 3,001 of 9,066 targets "Potential SPOF", 832 `fan-out-hub` and
   561 `fan-in-hub`: the floor of "Potential SPOF" is an absolute 5, with no rank condition,
   and tied values share a rank. A label carried by a third of the catalog says little. Raise
   the floors (`--potential-spof-floor`, `--fan-in-floor`, `--fan-out-floor`) or lower
   `--top-percent` until the counts are ones you can read; they are configuration and change
   no snapshot. A rank condition on "Potential SPOF" would change the rule of the label: that
   is a decision for an ADR and was not taken ([R9](docs/explanation/risks.md)).
5. Record the decision in `docs/explanation/reviews/data-gate.md`: continue, continue with a narrower
   scope, or fix the catalog first.

The token configuration and what to look at first in the report:
[docs/how-to/run-the-demo.md](docs/how-to/run-the-demo.md), "The data gate, for the operator".

## Status

Version 0.1.0, the MVP of the brief: no release has been cut, and the crates are unpublished
and carry no licence. What is done, what was verified and how, and what was not:
[docs/reference/status.md](docs/reference/status.md).

## Documentation

| | |
|---|---|
| [docs/explanation/brief.md](docs/explanation/brief.md) | the source of intent: product, semantics, decisions, process, acceptance |
| [docs/reference/status.md](docs/reference/status.md) | where the work stands, verified and not verified |
| [docs/how-to/run-the-demo.md](docs/how-to/run-the-demo.md) | one command for the whole product, then every command, request and click |
| [docs/explanation/architecture.md](docs/explanation/architecture.md) | components, schema, projections, metric catalogue, API contract, security, deployment |
| [docs/explanation/decisions/](docs/explanation/decisions/) | one record per decision, with the alternatives priced |
| [docs/explanation/risks.md](docs/explanation/risks.md) | the open risks |
| [docs/explanation/studies/](docs/explanation/studies/) | research and measurements; [the performance baseline](docs/explanation/studies/performance-baseline.md) |
| [docs/explanation/reviews/](docs/explanation/reviews/) | the gate packets |
| [docs/reference/harness.md](docs/reference/harness.md) | pinned tools, tasks, CI, the image, the manifests, the test application, every test that is not in `check` |
| [fixtures/README.md](fixtures/README.md) | the fixtures and their expected properties |
| [openspec/changes/target-mvp/](openspec/changes/target-mvp/) | the specifications and the plan |
| [CLAUDE.md](CLAUDE.md) | the invariants and the rules for whoever works here, agent or not |
