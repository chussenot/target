---
title: "ADR 0019: The Rust types are the schema, rendered by schemars, and the contract holds no float"
description: "Confirms change brief §5.2, with a new dependency, four rules on the types the study found, and a decision on how the OpenAPI document describes a proposal."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0019: The Rust types are the schema, rendered by schemars, and the contract holds no float

## Context

[Change brief](../brief-experiment-proposals.md) §5.2: one source for the schema, the Rust
types; a generated, committed JSON Schema file that `check` compares; YAML and JSON as two
serializations of one document; the digest on canonical JSON.

Evidence: [Proposal contract mechanics](../studies/proposal-contract-mechanics.md), questions 10
and 11.

- utoipa 6.0.0, which renders the OpenAPI document today, leaves the variants of a tagged enum
  open and ignores `rename_all_fields`: on 21 documents its schema agreed with serde on 16.
  schemars 1.2.3 agreed on 19; the two differences are a missing `u32` maximum and a `pattern`.
- serde-saphyr `=3.2.0` is compiled to read only. Writing needs its `serialize` feature: one
  crate more in the lock. Output was the same bytes across two processes. 86 hostile strings
  were read back with their type by PyYAML and by the Go reader of kubectl, under every option
  set except `yaml_12`, which lost 12 of them.
- serde accepts unknown fields through a unit variant of an internally tagged enum, whatever
  `deny_unknown_fields` says.
- Canonical JSON refuses floats and integers beyond 2^53 − 1.
- The label evidence of the dossier holds two floats, the betweenness of a `transit-point`
  (`crates/target-core/src/dto/targets.rs`, `Evidence::Transit`).

Not verified: the real contract, which has more shapes than the miniature of the spike; the
key order of schemars if another crate enables `serde_json/preserve_order`; anything below
marked "not run".

## Decision

Confirm §5.2, with these rules.

**Schema.** `target-proposal` derives `schemars::JsonSchema` (schemars `=1.2.3`, draft
2020-12). `schema_json()` is pretty-printed with sorted maps and a final line feed. A test
compares it with the committed `schemas/resilience-experiment-proposal.schema.json` and
rewrites the file only under `TARGET_UPDATE_SCHEMA=1`, which `mise run schema` sets: the
mechanism of `openapi/target.openapi.json`, copied.

**Types.**

- An internally tagged enum never has a unit variant: write `Variant {}`.
- Fields are renamed per variant, not by `rename_all_fields`.
- A rule beyond the types (a pattern, a range) is written twice, in the validation code and
  as a schema annotation. One test gives the same refused documents to serde with validation
  and to a JSON Schema validator on the committed file, and both must refuse them.
- **No float.** Durations are whole seconds, shares are whole percents, counts are integers.
  The evidence of a label is copied into the origin in a form of the contract's own, since
  the contract cannot name a type of `target-core`: its two betweenness values are decimal
  strings, as the dossier prints them.
- Unknown fields are refused everywhere, as in the existing documents.

**Serializations.** One document, read from YAML or JSON. The digest is SHA-256 over the
canonical JSON of the **parsed value**, so a YAML file and a JSON file of the same proposal
have one digest, and a comment or a reordering in the YAML changes nothing.

**YAML writer.** serde-saphyr `=3.2.0` with `serialize` added to the pin. `yaml_12` is never
set. A proposal file is written with `folded_wrap_chars: usize::MAX`; a manifest of the
adapter with `prefer_block_scalars: false`. In the adapter's types, every field the CRD types
as a string is a `DoubleQuoted<String>`: the quotes are a property of the type, not of the
writer's guess. Maps are `BTreeMap`. Tests assert quotes on the emitted text and through an
independent reader, never by reading back with serde-saphyr, which reads an unquoted `30`
into a `String`.

**OpenAPI.** The schema file is the authority. The OpenAPI document is 3.1.0, whose schemas
are JSON Schema 2020-12, so the schemars definitions are **spliced into it as JSON**, under
`components.schemas`, with `#/$defs/` rewritten, after utoipa has built the rest. The contract
types do not derive `utoipa::ToSchema`. A test asserts that the spliced definitions equal
those of the schema file. The plugin's types keep coming from the OpenAPI document. The
fallback, had the splice failed: the route documents an opaque object that names the schema
file, and the plugin's proposal types are generated from that file.

Run by task 5.1, on 2026-12-30: the splice holds and the fallback is not used. The schema is
`Proposal` and each definition takes that name as a prefix (`ProposalOrigin`), because `Sample`
and `LabelId` already name other types of the API. openapi-typescript 7.13.0 makes literal types
of a `const` and a discriminated union of a `oneOf` with a `const` tag; no type is `unknown`, and
the plugin compiles with them.

## Alternatives

| Option | Price |
|---|---|
| schemars for the file, spliced into OpenAPI (chosen) | Six crates new to the lock for schemars and one for the YAML writer. A splice step of our own between utoipa and the committed OpenAPI document, not spiked. Rules beyond types are written twice and held by a test. The `u32` maximum is missing from the schema: the contract uses `u8` and `u16`, or an explicit range |
| utoipa as the generator | No new crate. The schema accepts what the contract refuses: open variants, wrong field names until renamed by hand. A reader who validates against the file is told a document is valid when `proposal validate` refuses it |
| Derive both, schemars for the file and utoipa for OpenAPI | Two published descriptions of one type that differ on tagged enums, and plugin types generated from the looser one |
| A hand-written schema | No dependency. The types are written twice and drift; brief §5.2 refuses it |
| Floats in the contract, digest on another serialization | A second canonical form beside RFC 8785, and a digest that depends on how a float is printed |
| `quote_all: true` instead of `DoubleQuoted` | One option, no wrapper type. Every key and value quoted, which is unreadable in review, and the quoting is still a property of a call site, not of the type |

## Consequences

- Cargo unifies features across the workspace: `target-core` gets the YAML writer compiled in
  too. It gains no call to it.
- A share "below all" and a duration are integers in the proposal file: `30`, not `30s`. The
  adapter turns them into the quoted strings Litmus wants.
- A proposal carries the betweenness of its origin as text. Comparing origins
  ([ADR 0021](0021-lifecycle-computed-id-and-digest.md)) compares that text.
- `mise run schema` joins the tasks; [Change the HTTP API](../../how-to/change-the-http-api.md)
  gains the step when the capability ships.
- serde-saphyr now writes as well as reads, which raises the cost of R11
  ([risks](../risks.md), R45).
