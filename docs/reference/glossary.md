---
title: Glossary
description: The words TARGET uses in its output and its documentation, with one meaning each.
audience: everyone
status: active
updated: 2026-12-31
---

# Glossary

| Term | Means |
|---|---|
| Agent | an AI program that reads TARGET through the tools, as a signed-in user or with a static token |
| Analysis configuration | the excluded types, the thresholds and the platform entities. Printed in every output, never part of a snapshot |
| Articulation point, bridge | a node, or an edge, whose removal splits an island. A fact of connectivity, not of impact |
| Betweenness | how much a node or an edge lies on the shortest declared dependency chains between others |
| Blast radius | of `v`: every node that can reach `v`, so everything declared to require it, directly or not. Always an upper bound |
| Budget | of an answer to an agent: 30,000 characters of compact JSON. Past it, lists are shortened with their exact totals, or the answer is refused with its size |
| Catalog | the Backstage Software Catalog |
| Collapse guard | the refusal of a refresh that reads far fewer entities than the snapshot being served holds |
| Completeness | of an experiment proposal: `complete`, or `incomplete` with every reason. Read from the file alone |
| Coverage | how completely the catalog declares its entities and their dependencies |
| Dangling | a declared relation toward an entity the catalog does not hold |
| Declared | written in the catalog. TARGET knows nothing else, and does not observe what runs |
| Dossier | the page about one target |
| Draft | an experiment proposal that TARGET computed on request for one target and one label, and stored nowhere. The same snapshot file, tool version and analysis configuration give the same bytes. Almost always incomplete |
| Drift | the catalog changed while it was being read |
| Edge `u → v` | `u` requires `v`. Failure travels against the arrow |
| Entity ref | `kind:namespace/name`, in lower case |
| Experiment proposal | a standalone, versioned document that states one hypothesis about one target, the fault that would test it, the probes that observe it and its safety conditions, with the source of every fact the catalog may not know. A file a person reviews; TARGET never executes it |
| Experimental evidence | what one run showed: a result. Observed once, in one environment, and never merged with structural evidence |
| Exposure | of `u`: every node `u` can reach, so everything it is declared to require |
| Fan-in, fan-out | the distinct nodes that directly require a node, and that it directly requires |
| Finding | something the ingest noticed about the catalog, such as a dangling relation |
| Island | a connected part of projection U |
| Masked, excluded type | a component type that is crossed by dependency chains, never a target and never counted; `library` by default |
| Multi-provider API | an API that several entities declare to provide. What that means is ambiguous; every provider is read as required |
| Origin | of an experiment proposal: the snapshot id, the tool version, the analysis configuration, the target ref, the label id and the evidence of that label. What motivated the proposal, copied into it |
| Package | the files rendered from one complete experiment proposal: the Litmus manifests, a list of the files with their hashes, and a README for the person who runs them. Inert until that person starts it |
| Platform entity | an entity the operator marked as a known shared service. A badge only |
| Potential SPOF | a single catalog entity that many others are declared to require, across systems or owners. Whether it is replicated in production is unknown to the catalog |
| Precondition | of a run: the check of a probe before the first deletion. When it fails, nothing is deleted |
| Probe | an HTTP `GET` that a run repeats on one URL to see whether an entity answers |
| Projection D | the directed graph of Components, APIs and Resources and their dependency edges. Everything about impact |
| Projection U | the same graph without direction. Connectivity only |
| Proposals directory | the directory of proposal files and result files that `proposal status` and `serve` read. TARGET stores no proposal anywhere else, and the service never writes there |
| Reading | how the outcome of a run compares with the hypothesis: `supports`, `contradicts` or `inconclusive`. It never proves anything |
| Result | what one execution of a package showed, written to a file from the ChaosResult someone exported: the verdict as given and its reading, `supports`, `contradicts` or `inconclusive`. Observed once, in one environment; it never changes a label |
| Snapshot | the content of a catalog at one time, named by the hash of that content |
| Structural evidence | what the catalog declares, as the labels and the dossier show it: who requires what, and upper bounds |
| Target | a Component, an API or a Resource whose type is not excluded |
| Tool | one read-only question an agent can ask, answered by one route of the service: `target.get-dossier`. Backstage calls it an action |
| Upper bound | a count that takes every declared dependency as required. The real impact can be smaller; what nobody declared is not in it |
| What-if | the same analysis on a copy of the graph with something removed |
| Workload | the pods an experiment acts on: environment, namespace, kind, selector and service account. Not the target, which is an entity of the catalog |
| Workload hint | a Kubernetes annotation of an entity from which a draft reads a namespace or a selector. As old as the first ingest of the snapshot |

An origin that differs from the current snapshot is `changed`, or `gone`; "drift" is only about a catalog
that changed while it was read. The document behind these words, field by field:
[Experiment proposals](experiment-proposals.md).

## Edge classes

| Class | From the relation | Direction | In projection D |
|---|---|---|---|
| `technical` | `dependsOn` toward a Component or an API | the source requires the target | yes |
| `infrastructure` | `dependsOn` toward a Resource | the source requires the target | yes |
| `api-consumption` | `consumesApi` | the consumer requires the API | yes |
| `api-provision` | `providesApi` | **reversed**: the API requires its provider | yes |
| `containment` | `partOf` | child to parent | no |
| `ownership` | `ownedBy` | entity to owner | no |
| `unknown` | any other relation | as declared | no |

`memberOf`, `hasMember`, `childOf` and `parentOf` are recognized and not stored.

## Finding kinds

`dangling`, `unknown-relation`, `undecodable-entity`, `duplicate-entity`, `self-relation`,
`self-consumption` (a component consumes an API it provides), `multi-provider-api`,
`dependsOn-api`, `dependsOn-non-dependency-target`, `relation-target-kind-mismatch`.

## Parse statuses of an API definition

| Status | Means |
|---|---|
| `parsed` | every operation was read |
| `partial` | some operations were read |
| `no-operations` | it declares none |
| `unresolved-placeholder` | a `$text` or similar reference the catalog did not resolve; it is not fetched |
| `unsupported-format` | a format or a version that is not read |
| `invalid` | it could not be parsed |
| `limit-exceeded` | too large or too deeply nested to be read safely |
| `missing` | no definition is declared |

The reasons behind the words: [How to read what TARGET says](../explanation/reading-the-output.md) and
[Two kinds of evidence](../explanation/two-kinds-of-evidence.md).
