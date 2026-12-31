---
title: "ADR 0027: Probes are HTTP GET without headers, a precondition before the fault and a Continuous probe for the hypothesis"
description: "Confirms change brief §4.6 and corrects its reason: an operator-mode HTTP probe has no headers field at all. Decides the probe modes."
audience: contributors
status: approved
updated: 2026-12-31
---

# ADR 0027: Probes are HTTP GET without headers, a precondition before the fault and a Continuous probe for the hypothesis

**Approved at Gate 3 on 2026-12-30**, subject to task 3.3 ([Gate 3](../reviews/gate-3.md),
decision 14). That run is done ([Litmus confirmations](../studies/litmus-confirmations.md)) and
confirms the pair: it passes, it stops on its precondition with nothing deleted, and it stops when
the target ceases to answer. Amended on how soon a failed hypothesis probe stops the run, and on
2026-12-31 on the attempts of a check: a draft writes one ([below](#amendment-one-attempt-a-check)).

## Context

[Change brief](../brief-experiment-proposals.md) §4.6: a URL is never invented, `GET` only,
no credential; "Litmus HTTP probe headers are inline, so an endpoint that needs a token
cannot be probed in this iteration". §13 question 6 asks which mode expresses "keeps
answering during the fault".

Evidence: [Litmus pod deletion semantics](../studies/litmus-pod-delete-semantics.md),
question 6, run on 3.33.0.

- The inline `httpProbe` has `url`, `insecureSkipVerify` and `method`. **There is no
  `headers` field**: the API server refuses one. The brief's reason is wrong and its
  conclusion holds more strongly.
- Modes: `SOT`, `EOT`, `Edge`, `Continuous`, `OnChaos`. `Continuous` starts before the fault
  and runs until the check after it: every deletion and the recovery. `OnChaos` stops after
  `TOTAL_CHAOS_DURATION` seconds, which can be before the last round ends.
- `stopOnFailure: true` on an `SOT` probe: nothing is deleted. On a `Continuous` probe: the
  experiment patches its own engine to `stop`. With `false`, the fault goes on and the
  verdict is `Fail` at the end.
- `responseCode`, `probeTimeout` and `interval` are strings; an integer is refused.
  `initialDelaySeconds` is refused by the CRDs of the operator repository and accepted by those
  of the installation file ([ran](../studies/litmus-confirmations.md#the-api-server)).
- The `url` goes through Go `text/template`.

In the dossier, the surfaces of a component list the APIs it is declared to provide, each
with its providers and its operations, method in upper case and path template
(`crates/target-core/src/dossier/mod.rs`).

## Decision

Confirm §4.6, with the corrected reason.

**What a proposal says.** Each probe names the entity it observes, a URL, the expected
status and its timings in whole seconds. The URL is always `supplied`. Its resolution entry
lists **path candidates**: the `GET` operations of an OpenAPI definition whose path holds no
`{`, of an API the observed entity is declared to provide. They are read from the dossier's
surfaces and from nothing else; with no candidate, the entry says so. A draft never
assembles an address.

**What validation refuses.** A scheme other than `http` or `https`; user information in the
URL; a query or a fragment, because a token in a query would be written into the proposal, the
package and the API, and no rule can tell it from a harmless one; `{{` anywhere in it; a method other than `GET`; any header, in any form. A draft for an
endpoint that needs a token says the endpoint cannot be probed in this iteration.

**What validation cannot refuse.** A secret in the path of a URL, as in the address of a webhook, looks
like any other path: it is written into the proposal, the package and the API, and only a reviewer can
see it.

**What the adapter writes.** For each probe of the proposal, two Litmus probes on
the same URL. With several probes, every precondition is written before any hypothesis probe, to
keep a hypothesis probe from starting while a precondition is still checked, as the case
`pair-before-two` showed. Run since with two probes on the harness
cluster: with every endpoint answering, `Pass`; with the second precondition failing, no pod was
deleted and no hypothesis probe ran:

| Litmus probe | Mode | `stopOnFailure` | Role |
|---|---|---|---|
| `pre-<name>` | `SOT` | `true` | precondition: the target answers before anything is deleted |
| `hyp-<name>` | `Continuous` | `true` | hypothesis: it keeps answering through the fault and the recovery; a failure is also the abort condition |

`method.get.criteria` is `==`, `responseCode` the expected status as a quoted string,
`insecureSkipVerify: false`, and `probeTimeout`, `interval` and `attempt` are written from
the proposal. No `EOT` probe: `Continuous` already covers the recovery. No
`initialDelaySeconds` ([ADR 0022](0022-operator-mode-litmus-3-33.md)).

Run as this pair since. The abort is not immediate: the experiment patches its own engine and goes
on until the operator ends its pod, 0.1 to 14.5 s later in the runs. A hypothesis probe that failed
before the first deletion did not prevent it with one probe in the proposal. With two, the first
hypothesis probe runs while the second precondition is still checked, and its failure can end the
run with nothing deleted ([ADR 0025](0025-results-come-in-by-file.md), [R53](../risks.md)).

The role is in the name because the reading of a result needs it
([ADR 0025](0025-results-come-in-by-file.md)).

## Amendment: one attempt a check

Decided on 2026-12-31, after the gate, on a measurement: **a draft writes `attempts: 1`**. It wrote 3.
The bounds stay 1 to 255, the export writes what the proposal says, and a stored proposal keeps the
number it holds.

A check of three attempts passes when its third request is answered: it hides the outage the hypothesis is
about. Runs that read `contradicts`, on the test cluster
([Litmus confirmations](../studies/litmus-confirmations.md#attempts-of-a-check)); every other run read
`supports`:

| Workload | Attempts | One replica | Two replicas |
|---|---|---|---|
| stops abruptly, back in 1 to 3 s | 1 | 4 of 5 | 0 of 5 |
| | 2 | 0 of 3 | 0 of 3 |
| | 3 | 0 of 3 | 0 of 3 |
| stops gracefully, gone only once its replacement answers | 1, 2 or 3 | 0 of 11 | 0 of 11 |
| stops gracefully, needs 10 s to answer | 1, 2 or 3 | 11 of 11 | 0 of 11 |

**The price.** One lost request during the run is enough to read `contradicts`. None did in 15 runs of two
replicas with one attempt, on one idle node: a rate up to about 20 percent is not excluded. Two of the
eleven runs of two replicas that stop abruptly did lose one request, and none of them stopped.

**What it does not buy.** Two checks are 4 s apart, so a shorter outage can still fall between them, and a
graceful replacement of one pod gives no outage to see. No number of attempts tells one pod from two: a
`supports` says so ([ADR 0025](0025-results-come-in-by-file.md)), and the README of the package has the ready
pods counted before the start ([R61](../risks.md)).

| Option | Price |
|---|---|
| One attempt (chosen) | One lost request contradicts |
| Two | An outage under 2 s never stops the run: 0 of 3 on the workload that stops abruptly |
| Three, as before | The same, under 4 s |
| A shorter interval between checks | Fewer outages between two checks. More requests against the target, and a graceful replacement still gives nothing to see. Not measured |
| A number of replicas read from the cluster | The question answered at its source. TARGET, or the package, would need a permission to read the cluster, which [ADR 0017](0017-litmus-resources-as-files.md) keeps out |

## Alternatives

| Option | Price |
|---|---|
| `SOT` precondition and `Continuous` hypothesis, both stopping on failure (chosen) | Two request streams per probe against the target. A contradicted hypothesis ends as `Stopped`, which needs the reading rule of ADR 0025. A `Continuous` failure in the seconds between the precondition and the first deletion is read as a contradiction. Endpoints behind a token cannot be probed |
| `Continuous` alone | One probe. A target already failing reads as a contradiction, and pods are deleted under it |
| `OnChaos` for the hypothesis | Probes only while the fault is injected. It can stop before the last round ends and never sees the recovery |
| `stopOnFailure: false` on the hypothesis | The verdict is a plain `Fail`. Rounds go on deleting pods after the target stopped answering |
| Headers from a Secret reference | Token-protected endpoints. The operator-mode probe has no such field, so it means a command probe with a mounted secret: a credential path, which brief §5.6 excludes |
| Path candidates from the entity name or from conventions (`/healthz`) | A candidate for every draft. An invented URL, which §4.6 forbids |

## Consequences

- The probe runs in the experiment pod, in the namespace of the engine: the supplied address
  must be reachable from there. The README says it.
- A component that provides no API with a parsed OpenAPI definition, or only operations with
  path parameters, gets a draft with no path candidate. That is expected to be common.
- Each probe names its observed entity, which keeps dependent tolerance (brief §4.2)
  possible without a change of shape. It is not built.
- An API with several declared providers gives no candidate for any of them: which one
  answers is ambiguous. The spec settles the exact rule with a fixture.
