---
title: Tutorials
description: A course of seven lessons for a reader who is new to TARGET, from the first analysis of a small catalog to a deployment on a local Kubernetes cluster and the result of a recorded experiment.
audience: everyone
status: active
updated: 2026-12-31
---

# Tutorials

A course for a platform engineer who has never seen TARGET. Each lesson is one path, with a
result to check at every step. Do them in order: every lesson needs the first one, and the
sixth needs the fourth. The seventh needs the first only.

| Lesson | At the end you have | Time |
|---|---|---|
| 1. [Your first analysis](01-your-first-analysis.md) | the binary, a snapshot, and the Potential SPOF of a small catalog | 10 minutes, most of them the build |
| 2. [Read a dossier](02-read-a-dossier.md) | the dossier of a shared database, and what each section tells you | 10 minutes |
| 3. [Ask a what-if and compare two snapshots](03-what-if-and-diff.md) | the effect of a removal, and of a change of the catalog | 10 minutes |
| 4. [Serve the analysis and query it](04-serve-and-query.md) | the same answers over HTTP, behind a token | 10 minutes |
| 5. [See it in Backstage](05-see-it-in-backstage.md) | the table, the dossier, the what-if and the graph in a browser | 15 minutes |
| 6. [Deploy it on a local Kubernetes cluster](06-deploy-on-a-local-cluster.md) | a deployment followed from an empty volume to a restart | 15 minutes |
| 7. [From a label to an attached result](07-from-a-label-to-a-result.md) | one Potential SPOF followed to a draft, a package and the result of a recorded run; nothing runs | 10 minutes |

The lessons use the fixtures of this repository, small catalogs read from a file. You need no
Backstage, no credential and no catalog of your own. The tokens of lessons 4 to 6 are generated in
your terminal and stay on your machine.

Lessons 1 to 6 keep their snapshots in `$HOME/target-tutorial`, which lesson 6 removes. If you stop
before, remove that directory yourself. Lesson 7 has a directory of its own and removes it.

When you have a task of your own, go to the [how-to guides](../how-to/index.md).
