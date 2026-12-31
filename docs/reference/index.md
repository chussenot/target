---
title: Reference
description: Facts about the commands, the API, the configuration, the output, the deployment, the harness and where the work stands.
audience: everyone
status: active
updated: 2026-12-31
---

# Reference

## Interfaces

- [Command line](cli.md): the commands of `target` and the options of each
- [Exit status](exit-status.md): what `0`, `1` and `2` say
- [Configuration](configuration.md): every flag and environment variable with its default, and the fixed limits
- [HTTP API](http-api.md): the routes of `target serve`, their parameters, its tokens, and where the contract is
- [The Backstage plugin](plugin.md): its extensions, routes and proxy entry
- [The tools for agents](agent-tools.md): the ten read-only tools, their parameters, errors, limits and records
- [Kubernetes manifests](kubernetes-manifests.md): every setting of the base, what an overlay replaces, and what the sizes are based on

## What it computes and stores

- [Metrics](metrics.md): the dimensions of a target and their fields
- [Labels](labels.md): the rule, threshold and evidence of each
- [Output documents](output-documents.md): the JSON of each command and route
- [Experiment proposals](experiment-proposals.md): the proposal document, the sources of its facts, what makes it invalid or incomplete, the package exported from it, the result of a run, and the three facts of a stored proposal
- [Snapshot store](snapshot-store.md): the data directory, the snapshot file and its id
- [Glossary](glossary.md): the words of the output, the edge classes, the finding kinds

## The project

- [Development harness](harness.md): the pinned tools, the mise tasks, the workflows, the image, the test application, and every test that is not in `check`
- [Status](status.md): what is done, what was verified and how, and what was not

## Beside its subject

Reference that stays beside what it describes: the format and the rules of the fixtures, in
[`fixtures/README.md`](../../fixtures/README.md); the requirements, one spec per capability, in
[`openspec/specs/`](../../openspec/specs/), and what the active change adds to them, in
[`openspec/changes/experiment-proposals/`](../../openspec/changes/experiment-proposals/); the OpenAPI document,
[`openapi/target.openapi.json`](../../openapi/target.openapi.json); the JSON Schema of an experiment proposal,
[`schemas/resilience-experiment-proposal.schema.json`](../../schemas/resilience-experiment-proposal.schema.json).
