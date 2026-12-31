---
title: How-to guides
description: The steps for one task each, grouped by what you want to get done.
audience: users, contributors
status: active
updated: 2026-12-31
---

# How-to guides

Each page is the steps for one task, for a reader who has already decided to do it.

The first six groups are for those who use or run TARGET, the last three for those who work on this
repository. If you are new to it, begin with the [tutorials](../tutorials/index.md).

## Install and try

- [Install and build](install-and-build.md): the `target` binary on your path
- [Install shell completion](install-shell-completion.md): bash, zsh and fish
- [Run the demo](run-the-demo.md): the eleven acceptance points on fixtures, in one command

## Get data in

- [Ingest a catalog from Backstage](ingest-from-backstage.md): the read-only token, the first read, a private CA
- [Ingest from files](ingest-from-files.md): entity YAML or a graph file, with no network
- [Read a coverage report](read-a-coverage-report.md): how much the catalog declares
- [Take the data gate](take-the-data-gate.md): the first run on your own catalog, and the decision it ends with
- [Count the workload hints](count-workload-hints.md): one read-only command on your own snapshot, and the counts that say how many drafts could read a workload from your catalog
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
- [Use the output in scripts](use-the-output-in-scripts.md): JSON with jq, exit statuses, stable bytes

## Propose an experiment

- [Complete a draft and store it](complete-a-draft-and-store-it.md): from the command or the plugin to a validated file under review
- [Export a proposal and hand over the package](export-a-proposal.md): from a complete proposal, and what to give to whom
- [Prepare a namespace for an experiment](prepare-a-namespace-for-an-experiment.md): for whoever owns it, Litmus, the account and its permissions to review, and the checks before a package is applied
- [Attach the result of a run](attach-a-result.md): from the two exported files to a result beside the proposal, and what its reading does and does not say
- [Take the experiment gate](take-the-experiment-gate.md): for the operator, the first run on a cluster of their own, from a labelled target to the attached result

## Serve and integrate

- [Run the service](run-the-service.md): the token, the refresh, the readiness, the stop
- [Query the API with curl](query-the-api.md): pages, pinned snapshots, refusals
- [Install the plugin in your Backstage](install-the-plugin.md): the package, the proxy entry, the token kept on the server
- [Connect an AI agent](connect-an-agent.md): the backend plugin, the sign-in or the token, Claude Code, the check, the undo

## Deploy and operate

- [Deploy on Kubernetes](deploy-on-kubernetes.md): the image, the overlay, the Secret, and what is known before you deploy
- [Write a kustomize overlay](write-a-kustomize-overlay.md): your image, catalog, network rule, volume and resources
- [Bring a proposals directory to the service](bring-a-proposals-directory-to-the-service.md): a ConfigMap, a volume or git-sync, their prices, and how old the files are
- [Read the service logs](read-the-service-logs.md): why the snapshot does not change, and one request traced
- [Troubleshoot](troubleshoot.md): by message, symptom or problem type

## Contribute

- [Set up a development environment](set-up-a-development-environment.md): from a clone to a passing check
- [Run the checks](run-the-checks.md): which gate failed, how to run it alone, the usual fixes
- [Commit and open a pull request](commit-and-open-a-pull-request.md): a message the gate accepts, a draft with the template filled
- [Work a bead](work-a-bead.md): claim, close, tick, commit
- [Add a task to the plan](add-a-task-to-the-plan.md): the line in `tasks.md`, its blockers, its bead

## Change the code

- [Add a fixture](add-a-fixture.md): the entities, the expected facts, the oracle, the golden dossier
- [Change the HTTP API](change-the-http-api.md): the handler, the contract, the plugin's types, the recorded answers
- [Run the plugin in a browser](run-the-plugin-in-a-browser.md): see a change of the plugin in the test Backstage
- [Run the integration tests](run-the-integration-tests.md): the live test, the browser test, the smoke test
- [Record a benchmark](record-a-benchmark.md): compare a change, record a new baseline
- [Update the dependencies](update-the-dependencies.md): a crate or an npm package
- [Bump a pinned tool](bump-a-pinned-tool.md): the pin, the lockfile, both in one commit

## Document and decide

- [Write documentation](write-documentation.md): pick the section, write the front matter, register the page, run the gates
- [Write an ADR](write-an-adr.md): a decision with its alternatives priced
- [Write a study](write-a-study.md): one question, its evidence, its answer
- [Prepare a gate review](prepare-a-gate-review.md): the independent review and the packet
