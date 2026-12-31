---
title: "ADR 0018: Two new crates carry the boundary, and the contract crate owns canonical JSON"
description: "Confirms change brief §5.1 and decides its open point: canonical JSON moves to the contract crate and the core re-exports it."
audience: contributors
status: approved
updated: 2026-12-31
---

# ADR 0018: Two new crates carry the boundary, and the contract crate owns canonical JSON

## Context

[Change brief](../brief-experiment-proposals.md) §5.1 puts the proposal contract and the Litmus
adapter in two crates, so that "the adapter consumes the contract alone" holds at compile time,
and asks `mise run check` to verify the rule. It leaves one point open: canonical JSON lives in
`target-core`, and the contract needs it for its digest without depending on the graph.
[ADR 0017](0017-litmus-resources-as-files.md) adds that no Kubernetes or Litmus client library
enters the workspace.

Evidence: [Proposal contract mechanics](../studies/proposal-contract-mechanics.md), questions 12
and "Extra". The module `canonical_json` was compiled outside `target-core`, unchanged, with
serde, serde_json and thiserror, and its 14 tests pass there. A script over
`cargo metadata --no-deps` caught the eleven ways the spike broke the rule; `cargo tree` missed
three of them and `cargo deny` cannot state the rule as written. The spike did not
move the module in the root workspace; task 1.2 did, with every fixture and golden file unchanged.

## Decision

Confirm §5.1.

| Crate | Holds | May depend on, among the crates of TARGET |
|---|---|---|
| `target-proposal` | the contract: types, schema, validation, completeness, the id, the digest, reading and writing YAML and JSON, canonical JSON | none |
| `target-litmus` | the adapter: a complete proposal in, a package out | `target-proposal` |
| `target-core` | as today, plus generation, beside the dossier | `target-proposal` |
| `target-cli` | as today, plus the commands, the routes, the proposals directory | all three |
| `target-fixtures` | unchanged | none |

- **The rule covers every kind of dependency**: normal, development, build, optional,
  target-specific and renamed. `target-litmus` may not take `target-core` as a development
  dependency to build its test input: its tests read proposal files, and the tests that go from
  a snapshot to a package live in `target-cli`.
- **The grammar of a Kubernetes label** is in `target-proposal` too, since 2026-12-31: generation
  and the export hold a selector to it, and the contract is the one crate both may depend on.
- `target-core` does not depend on `target-litmus`: generation knows the contract and not the
  platform.
- **Canonical JSON and `sha256_hex` move to `target-proposal`, unchanged**, and
  `target-core::canonical_json` re-exports them. Every snapshot id, golden file and fixture
  must keep its bytes; the known-answer tests of `model` hold that.
- **`scripts/crate-deps.sh`** states the rule over `cargo metadata --no-deps` and the pinned
  jq. It runs in `[tasks.rust]`, so in `check`. It fails when a ruled crate does not exist,
  since the rule would then check nothing. Its self-test, `scripts/crate-deps_test.sh`, breaks
  the rule in the eleven ways of the study and runs in `lint-scripts`.
- **No client library.** `deny.toml` bans `kube`, `kube-client`, `kube-runtime`, `kube-core`
  and `k8s-openapi`, and `cargo deny` is already in `check`. No crate of Litmus exists to ban;
  the adapter writes its manifests from its own serde types.
- `target-proposal` and `target-litmus` keep the rule of `target-core`: no IO, no async, no
  clock. Files are read and written by `target-cli`.

## Alternatives

| Option | Price |
|---|---|
| `target-proposal` owns canonical JSON, `target-core` re-exports it (chosen) | The serialization behind every snapshot id lives in a crate named for proposals: a reader looking for it starts in the wrong place, and a change made there for proposals can move snapshot ids. Held by the known-answer tests and the fixtures, not by the structure. The move itself was compiled outside the core, not done in the root workspace |
| A fifth crate, `target-canonical` | The contract then depends on a crate of TARGET, against the letter of §5.1, and the rule needs one more clause. Nothing else is bought: no third user exists |
| Two copies of the module | Two implementations of RFC 8785 that must agree for ever; a snapshot id and a proposal digest could differ on the same value |
| One crate with modules and a lint | "The adapter reads the contract alone" becomes a convention. A `use` of the graph from the adapter compiles, and acceptance point 7 of the change brief cannot be shown |
| The rule in `cargo deny` only | It states the inverse rule, who may depend on the core, misses a ruled crate renamed away, and `wrappers = []` bans the member itself (study, question 12) |

## Consequences

- If generation ends up outside `target-core`, the core no longer depends on the contract and
  the re-export has no reason to exist: take the fifth crate then, and amend this ADR.
- `target-core` gains one dependency edge and no new external crate. `target-proposal` brings
  schemars and the `serialize` feature of serde-saphyr ([ADR 0019](0019-rust-types-are-the-schema.md)).
- The offline validation of generated manifests against the pinned CRDs is a test of
  `target-litmus` ([ADR 0022](0022-operator-mode-litmus-3-33.md)): its validator is a
  development dependency and never in the binary.
- Acceptance point 7 shows `cargo tree -p target-litmus --all-features --target all` without
  `target-core`, and the script's verdict.
- The table of crates is in [the architecture](../architecture.md) §2.
