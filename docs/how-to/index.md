---
title: How-to guides
description: The steps for one task each, grouped by what you want to get done.
audience: users, contributors
status: active
updated: 2026-12-30
---

# How-to guides

Each page is the steps for one task, for a reader who has already decided to do it.

## Install

- [Install and build](install-and-build.md): the pinned tools, the gates, the `target` binary and a first dossier
- [Install shell completion](install-shell-completion.md): bash, zsh and fish
- [Run the demo](run-the-demo.md): the acceptance points on fixtures in one command, then every command, request and click

## Get data in

- [Ingest a catalog from Backstage](ingest-from-backstage.md): the read-only token, the first read, a private CA
- [Ingest from files](ingest-from-files.md): entity YAML or a graph file, with no network
- [Read a coverage report](read-a-coverage-report.md): how much the catalog declares
- [Take the data gate](take-the-data-gate.md): the first run on your own catalog, and the decision it ends with
- [Choose a snapshot and keep fewer of them](choose-a-snapshot.md): read an older one, set the retention

## Analyse

- [Find the Potential SPOFs](find-potential-spofs.md): the label, its evidence, where to begin
- [Sort and filter the targets](sort-and-filter-targets.md): by dimension, kind, system, owner or label
- [Tune the label thresholds](tune-label-thresholds.md): when a label marks too many targets
- [Exclude component types](exclude-component-types.md): what is not a deployed unit
- [Mark platform entities](mark-platform-entities.md): set the known services aside
- [Write the dossier of a target](write-a-dossier.md): text, Markdown or JSON, with a link to Backstage
- [Ask a what-if](ask-a-what-if.md): remove entities or edges from a copy of the graph
- [Compare two snapshots](compare-two-snapshots.md): what changed in the catalog

## Serve

- [Run the service](run-the-service.md): the token, the refresh, the readiness, the stop
- [Query the API with curl](query-the-api.md): pages, pinned snapshots, refusals
- [Read the service logs](read-the-service-logs.md): why the snapshot does not change, and one request traced

## Integrate with Backstage

- [Install the plugin in your Backstage](install-the-plugin.md): the package, the proxy entry, the token kept on the server

## Deploy

- [Deploy on Kubernetes](deploy-on-kubernetes.md): the image, the manifests, the smoke test, and what is known before you deploy
- [Write a kustomize overlay](write-a-kustomize-overlay.md): your image, catalog, network rule, volume and resources

## Automate

- [Use the output in scripts](use-the-output-in-scripts.md): JSON with jq, exit statuses, stable bytes

## Troubleshoot

- [Troubleshoot](troubleshoot.md): by message, symptom or problem type

## Contribute

- [Run the plugin in a browser](run-the-plugin-in-a-browser.md): `target serve` on a fixture behind the proxy of the test Backstage
- [Bump a pinned tool](bump-a-pinned-tool.md): the pin, the lockfile, both in one commit
- [Write documentation](write-documentation.md): pick the section, write the front matter, register the page, run the gates
