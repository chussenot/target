---
title: "Declared and observed"
description: "Study 8 of the graph research brief, on paper: what traces could tell of the catalog, in one direction only, and the one count that would settle it."
audience: contributors
status: complete
updated: 2027-01-01
---

# Declared and observed

## Question

Could traces show where the catalog is wrong, and with what smallest exchange ([research brief](../brief-graph-research.md) §7.3, Q4)?

## Method

On paper. No tracing backend, no dependency, no format decided. Read: the relations study, the contents of `fixtures/backstage/real-catalog`, and the papers in full text. Traced, simulated and declared evidence are named as
such.

## Evidence

**The two directions are not worth the same.**

- *Seen and not declared* is a fact about the catalog: in this window, A called B, and no descriptor says so.
- *Declared and not seen* is not a finding. Sampling, instrumentation, the window or the load may explain it. On 16 services, with every request traced, the graph had 22 to 30 edges from one run to the next
  ([2512.12314v1](https://arxiv.org/abs/2512.12314), §3.1 and §4.5; E2, traced). On two of three benchmarks no tool recovered every known edge: "if two services do not exchange traffic during the experiment window, their
  relationship remains undiscovered" ([2510.15490v2](https://arxiv.org/abs/2510.15490), evaluation; E2, traced; added here).

**Matching a service to an entity.** A span carries `service.name`. An entity carries a name, a namespace, and perhaps an annotation that links it to its workload. Nothing makes them equal. A match on the name alone is a guess, of the
kind a proposal marks `inferred`; only a key declared by the owner, or a table written by a person, is a fact. How many entities carry a key: **unavailable**, the fixture kept no annotation.

**What can be compared.** Of the 5,831 stored dependency edges of the real catalog ([`edges.txt`](declared-and-observed/edges.txt)), 419 link two components, 588 consume or provide an API, and **4,824 have a resource at one end or both**. Only the first two kinds can match a call between two services: one edge, or the two API
edges between a consumer and a provider, read together. A resource shows in traces, when it does, as a client span without a service on the other side. So traces could speak of a sixth of what is declared, at best.

**A message broker breaks the pair.** A producer and a consumer share no call: the trace, when it goes through, shows A to the broker and the broker to B. A catalog declares the topic as a resource or an API, the broker alone, or nothing. Only in the first case do both sides
name one thing. With the broker alone, every producer seems to be linked to every consumer. Such pairs are to be counted apart, not matched.

**The smallest exchange.** A file, as results are: pairs of service names, with the window, the environment, the sampling, and who exported it. TARGET would read it and ask no backend. It would be a third kind of evidence, *traced*, and
would stay a document of its own, as a [result](../two-kinds-of-evidence.md) does.

**Which output would change.** At most one list beside the coverage report: "observed between A and B in this window, and not declared". No label, no rank, no dossier count: an observed edge added to the declared graph would mix two kinds. The dossier states already that undeclared
dependencies are in none of its counts.

## The one count

For the operator, on their side, and sharing counts only:

1. From one week of traces of one environment, list the distinct pairs (caller, callee) of `service.name`, without brokers, gateways and health checks.
2. How many of the services match one entity exactly, by name or by a declared key? By each way, separately.
3. Of the pairs whose two ends match, how many are declared, directly or through an API?

| Outcome | Then |
|---|---|
| few services match | names are the problem. Stop: a key has to be declared first |
| most pairs are declared | the catalog is right where it can be checked. Nothing to build |
| most services match, and many pairs are not declared | the list is worth a design |

No published measure of this share was found, here or in [Prior art](prior-art.md), within five searches.

## Answer

**Q4 is not testable today.** On paper it holds in one direction only, and the matching of names limits it before anything else. Missing: the count above.

## Confidence

High for the asymmetry, which two independent papers show. The rest is argument (E3).

## Effect on the design

None, and nothing to prepare: no key, no format, no annotation is proposed before the count.
