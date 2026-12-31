---
title: TARGET
description: Backstage topology and structural resilience intelligence. What TARGET is and is not, why it exists, its status, and where the documentation is.
audience: everyone
status: active
updated: 2026-12-31
---

# TARGET

Where should we look first when we investigate resilience?

A Backstage Software Catalog already declares which component depends on what, which API it
consumes and who provides it. Nobody reads those declarations as one graph. TARGET does: it
turns the catalog into a typed dependency graph, ranks the components, APIs, resources and
dependency edges that are structurally important, and explains each one in a **dossier**: why
it stands out, what its loss could affect, which surfaces could be probed, who to involve, and
what the catalog cannot tell.

From a label it can also draft an **experiment proposal**: a file that states one hypothesis, the
fault that would test it, and what a person still has to supply. A complete one is written as files
for LitmusChaos, and the result of a run somebody else made can be kept beside it. What the catalog
declares and what a run showed are two kinds of evidence, never merged
([why](docs/explanation/two-kinds-of-evidence.md)).

Dossiers are inputs for people and for other tools: architecture reviews, game days, fire
drills, experiments run elsewhere. TARGET describes and prioritizes. It never executes
anything.

It is one binary, `target`: commands that read a snapshot of the catalog, and `target serve`,
the same analysis over a read-only HTTP API, shown in Backstage by a frontend plugin with two
views: **Targets** (the ranked table with facets, the dossier of the selected target, a
what-if from it) and the **Topology Explorer** (the neighbourhood of one entity, expanded on
demand, never the whole catalog). The plugin calls the service through the Backstage proxy,
with `GET` only, and never holds the TARGET token. A second, backend plugin gives AI agents
ten read-only tools over the same analysis, through the MCP support of Backstage; it has run on
the test application only. Both are private to this repository and published to no registry. The service runs as one container on Kubernetes, one replica.

## How to read what it says

The analysis is only as good as what the catalog declares, and the words of every output say
so: everything is **declared**, every blast radius is an **upper bound** over declared
dependencies, a **Potential SPOF** says nothing of replicas or failover, and no score combines
the ranking dimensions. Each of these words, and the rules behind them:
[How to read what TARGET says](docs/explanation/reading-the-output.md).

## What it is not

- **One source.** The Backstage Software Catalog API, read-only, and nothing else. No runtime
  source: Tsuga, OpenTelemetry, AWS, GCP and Kubernetes are designed for, through the canonical
  graph of a snapshot, and not built.
- **No Datadog**, in any form.
- **No failure injection**, no experiment orchestration, no change to any infrastructure, and
  no integration with Toxiproxy or Chaos Mesh. TARGET computes hypothetical removals in memory
  (`target whatif`), drafts experiment proposals, and writes a complete one as files for
  LitmusChaos, stopped ([how](docs/how-to/export-a-proposal.md)). Somebody else applies and
  starts them, and can bring the result back as a file
  ([how](docs/how-to/attach-a-result.md)): TARGET talks to no cluster. The Litmus package:
  exported, run once on kind; not yet run by the operator.
- **Not in the MVP:** a database, per-user permissions, write endpoints, notifications, trend
  dashboards, multi-tenancy. TARGET reads the catalog with a service token, so every signed-in
  Backstage user, and every agent let in, sees the whole graph ([ADR 0008](docs/explanation/decisions/0008-service-token-visibility.md)).
- **Not validated on real data.** Everything here was built and measured on fixtures, generated
  catalogs and the example catalog of the test application. One real catalog was ingested and
  its coverage read, for [the data gate](docs/explanation/reviews/data-gate.md); no label was compared with an
  incident. No source shows that
  structural metrics on declared data predict the impact of real incidents
  ([risks](docs/explanation/risks.md), R1 and R2).

## Status

Version 0.3.1: the MVP of the brief, tagged here, and since then the experiment proposals,
built and not through their last gate. It is published nowhere, and the crates carry no
licence. The image is built here and pushed nowhere. The data gate, the first
run on a real catalog, was taken on 2026-12-30: continue. What is done, what was verified and how, and what was not:
[docs/reference/status.md](docs/reference/status.md).

## Documentation

The documentation is in [`docs/`](docs/index.md), sorted on the four
[Diátaxis](https://diataxis.fr/) sections, and is built as a site
(<https://chussenot.github.io/target/>).

| To | Read |
|---|---|
| learn it, step by step | [Tutorials](docs/tutorials/index.md): seven lessons, from [a first analysis](docs/tutorials/01-your-first-analysis.md) to a local cluster and [the result of a recorded experiment](docs/tutorials/07-from-a-label-to-a-result.md) |
| do one task | [How-to guides](docs/how-to/index.md): [install and build](docs/how-to/install-and-build.md), [ingest a catalog](docs/how-to/ingest-from-backstage.md), [take the data gate](docs/how-to/take-the-data-gate.md), [deploy on Kubernetes](docs/how-to/deploy-on-kubernetes.md), [connect an AI agent](docs/how-to/connect-an-agent.md), [set up to contribute](docs/how-to/set-up-a-development-environment.md) |
| look a fact up | [Reference](docs/reference/index.md): the [command line](docs/reference/cli.md), the [HTTP API](docs/reference/http-api.md), the [harness](docs/reference/harness.md), the [status](docs/reference/status.md) |
| understand why | [Explanation](docs/explanation/index.md): the [brief](docs/explanation/brief.md), the source of intent; the [architecture](docs/explanation/architecture.md); the [decisions](docs/explanation/decisions/index.md); the [risks](docs/explanation/risks.md); the [studies](docs/explanation/studies/index.md); the [gate reviews](docs/explanation/reviews/index.md) |

Beside what they describe: [fixtures/README.md](fixtures/README.md), the fixtures and their
expected properties; [plugins/backstage-plugin-target](plugins/backstage-plugin-target/README.md),
the plugin and its proxy configuration;
[plugins/backstage-plugin-target-backend](plugins/backstage-plugin-target-backend/README.md), the plugin for agents; [openspec/specs/](openspec/specs/), the specifications;
[openspec/changes/experiment-proposals/](openspec/changes/experiment-proposals/), the active change
and its plan, built up to its last gate; [openspec/changes/agent-tools/](openspec/changes/agent-tools/), the change
for agents; [CLAUDE.md](CLAUDE.md), the invariants and the rules for
whoever works here, agent or not.
