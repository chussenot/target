---
title: "ADR 0022: Operator mode on Litmus 3.33.0, and the package carries the upstream pod-delete ChaosExperiment unmodified"
description: "Confirms change brief §5.5 with one correction: an engine alone is not self-contained. Pins the version, the fault file and the CRD file by sha256."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0022: Operator mode on Litmus 3.33.0, and the package carries the upstream pod-delete ChaosExperiment unmodified

**Approved at Gate 3 on 2026-12-30**, subject to task 3.3 ([Gate 3](../reviews/gate-3.md),
decision 14). That run is done and confirms it ([Litmus confirmations](../studies/litmus-confirmations.md)):
the package's two resources run in operator mode, an engine without a ChaosExperiment waits and
starts by itself, and the fields on which the CRD files differ are refused as stated. Amended on
one point: where `labelMatchMode` goes.

## Context

[Change brief](../brief-experiment-proposals.md) §5.5 chooses operator mode, "a ChaosEngine
with inline probes, as plain manifests. Self-contained, checkable against CRDs". §0 asks for
the latest stable 3.x, pinned.

Evidence: [Litmus operator mode](../studies/litmus-operator-mode.md).

- **Version.** `3.33.0` is the highest tag present on all five repositories. `3.34.0` exists
  on two component repositories and as two images, with no chart, no runner image and no
  operator manifest: it is not a release. The release pages of GitHub could not be reached,
  so "latest stable" rests on tags and artifacts.
- **An engine is not enough** (ran, [output](../studies/litmus-confirmations.md#the-engine)). Patched to `active` without a
  `pod-delete` ChaosExperiment in its namespace, an engine starts nothing; the operator
  retries, and when the ChaosExperiment is applied the waiting engine starts by itself.
- **Three CRD files exist for 3.33.0 and differ on ChaosEngine.** The file on GitHub Pages
  declares `labelMatchMode`, on `spec.selectors.workloads[]` and not on `appinfo`, where the
  two files run refuse it, and `runProperties.initialDelaySeconds`, and no `sloProbe`; the
  copies of the operator repository and of ChaosCenter declare `sloProbe` and
  `evaluationTimeout` and lack the first two. The Pages file is not in the tree at the tag.
- **The schemas are half open** (ran, output of the 13 dry runs not kept; task 3.3 runs them
  again): types, patterns and probe requirements are enforced;
  anything is accepted directly under `.spec` and under `components`; a ChaosResult accepts
  any content.
- ChaosCenter keeps probes, projects and the infrastructure in its own database (read, not
  run).

## Decision

Confirm §5.5: **operator mode, one mode, Litmus 3.33.0**, API version
`litmuschaos.io/v1alpha1`. ChaosCenter is documented in the study and not built.

Correct "self-contained". A package holds:

| File | Is |
|---|---|
| `manifests/chaosengine.yaml` | generated from the proposal ([ADR 0023](0023-inert-export-without-owner-opt-in.md)) |
| `manifests/chaosexperiment-pod-delete.yaml` | `faults/kubernetes/pod-delete/fault.yaml` of `chaos-charts` 3.33.0, **byte for byte**, sha256 `f9c236981d17c1ad90a15031e9021b0748fa2b8f97697074eaed4e725f0a54f0`. It names no namespace |
| `package.json` | the manifest of the package: files and hashes, proposal id and digest, tool version, Litmus version, the hash and source of the vendored file |
| `README.md` | for the person who runs it |

The two manifests sit in `manifests/`, apart from `package.json` and the README: a
`kubectl apply -f` on the root of the first layout, where the four files were side by side,
met `package.json`, of kind `LitmusPackage`, and failed or applied half. The upstream fault
file has no `metadata.namespace`: applied without `-n` it goes to the namespace of the
current context and replaces a `pod-delete` ChaosExperiment there. The README therefore gives
one command per file, each with `-n <namespace>`, and says the root of a package is not a
GitOps source (Gate 3 review, M2; [R40](../risks.md)).

It does **not** hold what the cluster must already have, and the README lists it: the three
CRDs, a `chaos-operator` 3.33.0 that watches the namespace, the service account with its
Role, the three images, and a network path from the experiment pod to each probe URL.

The README carries two warnings about the ChaosExperiment, in these terms: applying it
**replaces** a `pod-delete` ChaosExperiment already in that namespace, and applying it while
an engine set to `active` waits for it **starts that engine**.

**Pins, by content.** The fault file is compiled into `target-litmus`. The CRDs are vendored
for the tests from
`https://litmuschaos.github.io/litmus/litmus-operator-v3.33.0.yaml`, sha256
`0e91c8b555d92ae04464813dd65f7aac2df279731670116f9a67678616a5a8d4`. A test recomputes both
hashes. That file is chosen because it is the one an operator-mode installation applies and
the harness installs from; it is addressable by URL and hash, not by tag.

**The adapter emits no field on which the three CRD files differ**: no `labelMatchMode`, no
`initialDelaySeconds`, no `sloProbe`, no `evaluationTimeout`. A package is then valid on a
cluster installed from any of the three.

**Validation.** In `check`, a test of `target-litmus` validates every golden manifest against
the vendored CRD schemas with a validator that refuses unknown fields where the schema is
closed. It catches wrong types, unquoted strings, bad enumerations and malformed probes. It
cannot catch a misspelt or obsolete field directly under `.spec`: the adapter's own closed
types are the guard there, and the run on kind is the only evidence that a package works.

A proposal that asks for another Litmus version or mode is refused: `litmus-version-mismatch`.

## Alternatives

| Option | Price |
|---|---|
| Operator mode, the ChaosExperiment carried unmodified (chosen) | Applying the package can replace a ChaosExperiment and start a waiting engine: two warnings a reader may skip. The fault's image is named by tag, as upstream writes it, not by digest. Its `imagePullPolicy: Always` stays, so the harness patches a copy. One pinned version against monthly releases |
| Reference the ChaosExperiment, do not carry it | A smaller package that cannot replace anything. The fault image, command and defaults are then whatever the namespace holds: the installed one sets `FORCE` to `"true"`, and nothing in the package says which version runs |
| Carry a modified ChaosExperiment (image by digest, another pull policy, another name) | A reproducible image. TARGET then maintains a fault definition, and "unmodified, identified by its hash" can no longer be checked by anyone |
| ChaosCenter mode | The mode most installations of Litmus 3 use. The package depends on state outside it, saving an experiment writes to ChaosCenter, and the unit applied is an Argo Workflow: none of it was run |
| Vendor the CRDs of the operator repository at the tag | Addressable by tag. It refuses `labelMatchMode`, which the published installation file declares, and it is not what the documented installation applies |
| Follow the newest Litmus instead of a pin | No bump to do. Golden files and CRD validation lose their meaning at each release |

## Consequences

- "Self-contained" is narrowed to: the package needs no state of ChaosCenter and no other
  file of TARGET. The prerequisites are listed, not shipped.
- A bump of Litmus is a change with its own evidence: new hashes, golden files regenerated,
  the run on kind repeated ([risks](../risks.md), R41).
- The run on kind needs about 620 MB of images loaded into the node and a patched pull
  policy, in the harness only (R44).
- Later faults (latency, loss, CPU and memory stress) run a privileged helper on a node:
  "namespaced resources only" would be true of their manifests and false of their effect.
  None is built; the study says what each needs.
