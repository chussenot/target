---
title: Proposal contract mechanics
description: "Questions 10 to 12 of the change brief §13 and the sharing of canonical JSON (§5.1): writing YAML with serde-saphyr 3.2.0, generating the JSON Schema, enforcing the crate dependency rule in check."
audience: contributors
status: complete
updated: 2026-12-30
---

# Proposal contract mechanics

## Question

From [the change brief](../brief-experiment-proposals.md) §13 and §5.1:

- **10.** Which YAML crate is in the workspace, and can it write deterministic output in which a value a CRD types as a string stays a string?
- **11.** How is the JSON Schema generated from the Rust types, and how does a committed schema file follow `openapi/target.openapi.json`?
- **12.** How does `mise run check` enforce "`target-litmus` depends on `target-proposal` only, `target-proposal` on nothing else of TARGET"?
- **Extra.** How does the contract share canonical JSON and the digest without depending on the graph?

## Method

Code in `spikes/proposal-contract/`, a workspace of its own, built outside the repository (`./run.sh`). Rust 1.100.1, serde 1.0.230, serde_json 1.0.157, at commit `36f978a`.

- `yaml-emit`: a ChaosEngine-shaped value and 86 hostile strings (`true`, `30`, `0`, the empty string, `null`, `yes`, `0x1F`, `1e3`, `12:30:45`, `<<`, a date, control characters) written under six option sets, twice in two processes. `check-readers.sh` reads them back with PyYAML 6.0.3 and with the Go reader of kubectl 1.37.4 (`kubectl patch --local`, no cluster), and compares type and value.
- `schema-gen`: a miniature contract deriving both `schemars::JsonSchema` and `utoipa::ToSchema`. `check-schemas.py` gives 21 documents to python-jsonschema 4.26.0 on each schema and compares with what serde accepts. `tests/schema_file.rs` copies the committed-copy test of the OpenAPI document.
- `deps-rule`: an empty four-crate workspace with the names of §5.1. `crate-deps_test.sh` breaks the rule eleven ways and records what a `cargo metadata` script, `cargo tree` and `cargo deny check bans` (0.22.3) notice.
- `canonical-extract`: compiles `crates/target-core/src/canonical_json/` by `#[path]`, unchanged, with serde, serde_json and thiserror only.

Everything below was run unless marked *read*.

## Evidence

### 10. YAML

The crate is [serde-saphyr 3.2.0](https://docs.rs/serde-saphyr/3.2.0/serde_saphyr/), pinned `=3.2.0`, MIT OR Apache-2.0, the latest on crates.io today, one owner, `status = "actively developed"` in its manifest (*read*; [the parsing study](api-definition-parsing.md) chose it). **The workspace compiles it to read only**: `default-features = false, features = ["deserialize"]`. Writing needs the `serialize` feature. In the root lock that adds one crate, nohash-hasher 0.2.0 (Apache-2.0 OR MIT); base64, zmij and num-traits are there already. `cargo deny check` with the root `deny.toml` passes on the spike workspace.

| Options | Text over 80 characters | Text with line breaks | PyYAML (YAML 1.1) | kubectl (Go) |
|---|---|---|---|---|
| default | folded block `>-`, unless it needs quotes | literal block | 86/86 strings | 86/86 |
| `prefer_block_scalars: false` | one line | `"a\nb"` | 86/86 | 86/86 |
| `folded_wrap_chars: usize::MAX` | one line | literal block | 86/86 | 86/86 |
| `quote_all: true` | one line, every value single-quoted | `"a\nb"` | 86/86 | 86/86 |
| `DoubleQuoted<String>` on a field | not tried; every value written `"…"` | `"a\nb"` | 86/86 | 86/86 |
| `yaml_12: true`, blocks off | one line | `"a\nb"` | refuses the file (`<<`) | **74/86**: `yes`, `no`, `on`, `off` become booleans |

- Same bytes twice in one process and across two processes, for all twelve files. Struct fields come in declaration order, `BTreeMap` keys sorted. No anchor, alias, tag or document marker: anchors exist only through the `RcAnchor` wrappers (*read*).
- Without `yaml_12`, the emitter double-quotes every string a YAML 1.1 reader would resolve to something else: `annotationCheck: "true"`, `value: "30"`, `value: ""`, a label `"3.30"`. It leaves `parallel` and `stop` plain.
- **The crate's own reader proves nothing about quotes**: it reads an unquoted `value: 30` into a `String` field. Only the two independent readers show the type.
- Reading honours `deny_unknown_fields` and refuses a duplicate key. The same value read from YAML and from JSON gives one canonical JSON and one digest.

### 11. JSON Schema

How the OpenAPI document is held today (*read*, `crates/target-cli/src/serve/openapi.rs` and `tests/serve_openapi.rs`): `document_json()` is `serde_json::to_string_pretty` plus a line feed, maps sorted; `served_document_equals_the_committed_copy` compares it with `openapi/target.openapi.json` and writes that file only under `TARGET_UPDATE_OPENAPI=1`, which `mise run openapi` sets. `check` reaches it through `cargo test --workspace`. The spike's copy of that test fails without the file, writes it when asked, passes, and fails on a one-word tamper.

[schemars 1.2.3](https://docs.rs/schemars/1.2.3/schemars/) (MIT, draft 2020-12 by default, `$defs`; six crates new to the lock) against utoipa 6.0.0 lifted out of an OpenAPI document (`#/components/schemas/` rewritten to `#/$defs/`). Both outputs are identical across two processes.

| Shape | serde | schemars 1.2.3 | utoipa 6.0.0 |
|---|---|---|---|
| struct, `deny_unknown_fields` | refuses unknown | `additionalProperties: false` | same |
| internally tagged enum, `deny_unknown_fields` | refuses unknown | `oneOf`, each variant closed, tag as `const` | `oneOf`, **variants left open**; no attribute closes one |
| unit variant of such an enum | **accepts unknown fields** | closed | open |
| `rename_all_fields` | applies | applies | **ignored**: documents `duration_seconds` |
| plain enum | | `enum`; `oneOf` of `const` when variants carry doc comments | `enum`, variant comments dropped |
| `u8`, `u16` | refuses out of range | `minimum` and `maximum` | `minimum: 0` only |
| `u32` | refuses out of range | `minimum: 0` only | same |
| `Option<T>` with `default` | absent or null | `["T", "null"]`, not required | same |

On the 21 documents the schemars schema agrees with serde on 19; the two differences are the missing `u32` maximum and a `pattern`, which is a schema-only rule serde does not know. The utoipa schema agrees on 16, and refused the valid document until the renames were written variant by variant. A schemars schema of a tagged union does not survive a round trip through utoipa's `Schema` type.

### 12. Dependency rule

`cargo metadata --no-deps` lists what each manifest declares: every kind, optional, target-specific and renamed dependencies, without resolution or network. 0.07 s on the root workspace.

| Violation | `cargo metadata` + jq | `cargo tree -p target-litmus -e all` | `cargo deny` `wrappers` |
|---|---|---|---|
| adapter → core: normal, dev, build, renamed | caught | caught | caught |
| adapter → core: optional, target-specific | caught | missed without `--all-features --target all` | caught |
| contract → core, dev-dependency | caught | missed | caught |
| contract → core, cli or adapter, normal | caught | Cargo refuses the cycle | Cargo refuses the cycle |
| a ruled crate renamed away | caught ("the rule checks nothing") | not applicable | silent |

cargo-deny states the inverse rule, who may depend on `target-core`. It cannot say "the contract depends on nothing of ours" without one line per other crate, and `wrappers = []` bans the member itself.

### Extra. Canonical JSON

`canonical_json` (1,065 lines with its 14 tests) builds and passes outside `target-core` with serde, serde_json and thiserror. The digest is `sha256_hex`, nine private lines in `model/mod.rs`, over sha2. Nothing outside `target-core` names the module (*read*). It refuses floats and integers beyond 2^53 − 1.

## Answer

**10.** serde-saphyr `=3.2.0` fits, with the `serialize` feature added. Output is deterministic. Never set `yaml_12`. The default already keeps string-typed values strings for Go and for PyYAML; `DoubleQuoted` makes it a property of the type instead of a heuristic.

**11.** schemars `=1.2.3`, with the committed-copy test. utoipa cannot be the generator: it does not render `deny_unknown_fields` on enum variants, so its schema accepts what the contract refuses. Hand-writing duplicates the types.

**12.** A script over `cargo metadata --no-deps` and jq (pinned): it states the rule as written, is closed to crates not yet created, and caught all eleven cases.

**Extra.** Option (b).

| Option | Price |
|---|---|
| (a) new crate `target-canonical` | a fifth crate; the contract then depends on a TARGET crate, against the letter of §5.1; the rule needs one more clause |
| (b) `target-proposal` owns it, `target-core` re-exports it (chosen) | the snapshot id's serialization lives in a crate named for proposals; guarded by the known-answer tests of `model` and the fixtures |
| (c) duplicate | two implementations of RFC 8785 that must agree for ever |

```mermaid
flowchart LR
  CLI[target-cli] --> CORE[target-core: graph, dossier, generation]
  CLI --> LIT[target-litmus]
  CORE --> PROP[target-proposal: contract, canonical JSON, digest]
  LIT --> PROP
  CLI --> PROP
```

§5.1 already makes `target-core` depend on the contract (generation sits with the dossier), so (b) adds no edge and no crate, and Cargo itself then refuses a normal dependency from the contract back to the core.

## Confidence

- High for 10 and 12: run, with independent readers and negative cases. The CRD and the API server were not involved; that is the Litmus study's.
- High for 11 on the shapes tested; the real contract will have more. Not verified: schemars' key order if another crate enables `serde_json/preserve_order` (*read*: it follows that feature).
- Medium for the Extra: the module was compiled outside the core, not moved. Not run: the root workspace with any of these changes.

## Effect on the design

1. **Corrects §13.10.** The YAML crate is present but cannot write as configured. Add `serialize` to the pin: one line in `Cargo.toml`, one crate in the lock.
2. **Narrows §5.6.** "Emitted as quoted strings" holds by default only where a plain scalar would change type. Recommended: `DoubleQuoted<String>` on the adapter's string-typed fields (`annotationCheck`, env `value`, label and annotation values), `prefer_block_scalars: false` for manifests, `folded_wrap_chars: usize::MAX` for the proposal file, `yaml_12` off, maps as `BTreeMap`. Test quotes on the emitted text, not by reading it back with serde-saphyr.
3. **Confirms §5.2**, with schemars as a new dependency of `target-proposal`: `schema_json()`, a test against a committed file, `TARGET_UPDATE_SCHEMA=1` behind `mise run schema`. Open for the API design: the OpenAPI document must also describe a proposal, and utoipa's rendering of it is looser. Either derive both and name the schema file as the authority, or reference the file.
4. **Tightens §6.** In an internally tagged enum, write `Variant {}`, never a unit variant: serde lets unknown fields through it. Rename fields per variant. Rules beyond types (patterns, ranges) need code and a schema annotation that say the same; add a test giving refused documents to both. Doc comments become schema descriptions.
5. **Constrains §5.2.** A digest on canonical JSON means no float in the contract: durations and percentages are integers. Take the digest of the parsed value, so YAML and JSON agree.
6. **Confirms §5.1** with `scripts/crate-deps.sh` in `[tasks.rust]` and its self-test in `lint-scripts`, checking every dependency kind. Acceptance point 7 can show `cargo tree -p target-litmus --all-features --target all`.
7. **Decides the open point of §5.1** as option (b), moved unchanged so every existing document keeps its bytes. If generation ends up outside `target-core`, take (a) instead and amend the rule.
