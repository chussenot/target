---
title: TARGET
description: Backstage topology and structural resilience intelligence: the documentation, sorted by the question a reader asks.
audience: everyone
status: active
updated: 2026-12-30
---

# TARGET

Where should we look first when we investigate resilience?

`target` reads a Backstage Software Catalog as one typed dependency graph, ranks the
components, APIs, resources and dependency edges that are structurally important, and explains
each one in a dossier. It describes and prioritizes; it never executes anything. Everything it
says is **declared** in the catalog, and every blast radius is an **upper bound** over declared
dependencies: [How to read what TARGET says](explanation/reading-the-output.md).

Nothing here was run against a real catalog yet: [Status](reference/status.md).

## How this documentation is organised

It follows [Diátaxis](https://diataxis.fr/): four sections, each answering one kind of
question.

| Section | Answers | Start with |
|---|---|---|
| [Tutorials](tutorials/index.md) | "I am new: walk me through it" | Being written; until then, [Run the demo](how-to/run-the-demo.md) |
| [How-to guides](how-to/index.md) | "How do I do this?" | [Install and build](how-to/install-and-build.md) |
| [Reference](reference/index.md) | "What are the facts?" | [Command line](reference/cli.md) |
| [Explanation](explanation/index.md) | "Why is it like this?" | [How to read what TARGET says](explanation/reading-the-output.md) |

## Outside this site

Markdown that stays beside what it describes, in the
[repository](https://github.com/chussenot/target):

| | |
|---|---|
| [`fixtures/README.md`](../fixtures/README.md) | the fixtures and their expected properties |
| [`plugins/backstage-plugin-target/README.md`](../plugins/backstage-plugin-target/README.md) | the Backstage plugin: what it adds to an application, its proxy configuration, how to work on it |
| [`openspec/changes/target-mvp/`](../openspec/changes/target-mvp/) | the specifications and the plan |
| [`CLAUDE.md`](../CLAUDE.md) | the invariants and the rules for whoever works here, agent or not |
