---
title: TARGET
description: "Backstage topology and structural resilience intelligence: the documentation, sorted by the question a reader asks."
audience: everyone
status: active
updated: 2026-12-31
---

# TARGET

Where should we look first when we investigate resilience?

`target` reads a Backstage Software Catalog as one typed dependency graph, ranks the
components, APIs, resources and dependency edges that are structurally important, and explains
each one in a dossier. It describes and prioritizes; it never executes anything. Everything it
says is **declared** in the catalog, and every blast radius is an **upper bound** over declared
dependencies: [How to read what TARGET says](explanation/reading-the-output.md).

One real catalog was ingested, for the [data gate](explanation/reviews/data-gate.md); everything else
was run on fixtures and generated catalogs: [Status](reference/status.md).

## Start here

| You want to | Read, in this order |
|---|---|
| **use it**: find where to look first in a catalog | [Your first analysis](tutorials/01-your-first-analysis.md), then [Read a dossier](tutorials/02-read-a-dossier.md); on your own catalog, [Ingest a catalog from Backstage](how-to/ingest-from-backstage.md) and [Read a coverage report](how-to/read-a-coverage-report.md) |
| **run it** for others | [Serve the analysis and query it](tutorials/04-serve-and-query.md) and [Deploy it on a local Kubernetes cluster](tutorials/06-deploy-on-a-local-cluster.md); then [Take the data gate](how-to/take-the-data-gate.md), [Deploy on Kubernetes](how-to/deploy-on-kubernetes.md) and [Install the plugin in your Backstage](how-to/install-the-plugin.md) |
| **work on it** | [Set up a development environment](how-to/set-up-a-development-environment.md), [Architecture](explanation/architecture.md), then [Work a bead](how-to/work-a-bead.md) |

## How this documentation is organised

It follows [Diátaxis](https://diataxis.fr/): four sections, each answering one kind of
question.

| Section | Answers | Start with |
|---|---|---|
| [Tutorials](tutorials/index.md) | "I am new: walk me through it" | [Your first analysis](tutorials/01-your-first-analysis.md) |
| [How-to guides](how-to/index.md) | "How do I do this?" | [Install and build](how-to/install-and-build.md) |
| [Reference](reference/index.md) | "What are the facts?" | [Command line](reference/cli.md) |
| [Explanation](explanation/index.md) | "Why is it like this?" | [How to read what TARGET says](explanation/reading-the-output.md) |

The records of the project: the [decisions](explanation/decisions/index.md), the
[studies](explanation/studies/index.md) and the [gate reviews](explanation/reviews/index.md).

## Outside this site

Markdown that stays beside what it describes, in the
[repository](https://github.com/chussenot/target):

| | |
|---|---|
| [`fixtures/README.md`](../fixtures/README.md) | the fixtures and their expected properties |
| [`plugins/backstage-plugin-target/README.md`](../plugins/backstage-plugin-target/README.md) | the Backstage plugin: what it adds to an application, its proxy configuration, how to work on it |
| [`plugins/backstage-plugin-target-backend/README.md`](../plugins/backstage-plugin-target-backend/README.md) | the Backstage backend plugin for agents, not finished: its configuration, its client of the service, how to work on it |
| [`openspec/specs/`](../openspec/specs/) | the specifications of what is built, one per capability |
| [`openspec/changes/experiment-proposals/`](../openspec/changes/experiment-proposals/) | the active change: what it adds to the specifications, and the plan |
| [`openspec/changes/archive/2026-12-30-target-mvp/`](../openspec/changes/archive/2026-12-30-target-mvp/) | the plan of the MVP, archived |
| [`CLAUDE.md`](../CLAUDE.md) | the invariants and the rules for whoever works here, agent or not |
