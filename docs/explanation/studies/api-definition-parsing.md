---
title: API definition parsing
description: Spike 4 of brief §13. Lenient operation extraction, parser choice, limits, parse statuses, raw definition retention.
audience: contributors
status: complete
updated: 2026-12-29
---

# API definition parsing

## Question

How should TARGET extract operations from OpenAPI 3, Swagger 2, AsyncAPI 2 and 3, protobuf and GraphQL definitions, safely? What limits, which parse statuses, and is the raw definition kept (brief §5)?

## Method

`spikes/api-parsing/` (`run.sh <work-dir>` reruns it) on Rust 1.100.1, release build. A typed extractor reads only version keys, `paths`, `webhooks`, `channels` and `operations`. Each input runs in its own process on a 2 MiB thread, with peak heap from a counting allocator, a 30 s timeout and a 4 GB address-space cap. Timings are from one run on a shared VM.

## Evidence

Crates, checked on crates.io and the RustSec advisory database today:

| Crate | Version (date) | Finding | Verdict |
|---|---|---|---|
| serde_json | 1.0.157 (2026-12-07) | RUSTSEC-2026-0650 stack overflow fixed in this version | use, floor 1.0.157 |
| [serde-saphyr](https://crates.io/crates/serde-saphyr) | 3.2.0 (2026-12-25) | budgets, merge keys, no advisory, MSRV 1.89; one owner, 17 releases in 180 days | use, pin exactly |
| [protox-parse](https://crates.io/crates/protox-parse) | 0.10.0 (2026-10-07) | single file, no import resolution | use |
| [apollo-parser](https://crates.io/crates/apollo-parser) | 0.8.8 (2026-12-14) | error tolerant, recursion and token limits | use |
| graphql-parser | 0.4.1 (2024-12-03) | fine in tests, stale | no |
| serde_yaml | 0.9.34+deprecated (2024-03) | deprecated | no |
| serde_yml / libyml | 0.0.13 | RUSTSEC-2025-0068 / 0067, unsound | no |
| serde_yaml_ng | 0.10.0 (2024-05) | depends on unmaintained unsafe-libyaml (RUSTSEC-2024-0449) | no |
| yaml_serde, serde_norway | 0.10.7, 0.9.42 | hostile results below | no |
| openapiv3, oas3, asyncapi | 2.2.0, 0.22.0, 0.2.0 | typed full models, one version line each (read only) | no |

Real definitions (all extracted correctly unless noted):

| Input | Size | Time | Peak heap | Operations |
|---|---|---|---|---|
| Petstore 2.0 / 3.0.4, JSON and YAML | 14-23 kB | ≤1.3 ms | ≤0.3 MB | 20 / 19 |
| GitHub REST 3.0.3 JSON | 14.7 MB | 16 ms | 0.4 MB (generic `Value`: 68 MB) | 1307 |
| Same, YAML | 11.4 MB | 300-370 ms | 0.8 MB (yaml_serde: 156 MB) | 1307 |
| Stripe 3.0.0 YAML | 6.6 MB | 160-195 ms | 0.3 MB | 612 |
| Kubernetes Swagger 2 JSON | 4.4 MB | 5 ms | 0.3 MB | 1175 |
| AsyncAPI 2.6 and 3.1 examples (7) | ≤10 kB | <1 ms | ≤0.1 MB | 1-4 |
| googleapis compute.proto | 4.1 MB | 66 ms | 41 MB | 1011 |
| pubsub, spanner, longrunning, helloworld | ≤122 kB | ≤2 ms | ≤1.3 MB | 25, 17, 5, 3 |
| GitHub GraphQL SDL | 1.6 MB | 24 ms | 6 MB | 317 |

The GitHub YAML has 618k parser events, 519k nodes, depth 22; Stripe has depth 26.

Hostile inputs (serde-saphyr with the budgets below):

| Input | serde-saphyr | yaml_serde / serde_norway |
|---|---|---|
| Alias bomb, <1 kB | rejected, ≤70 ms, ≤45 MB (defaults: 400 ms, 200 MB) | typed: skipped cheaply; `Value`: rejected |
| 20k aliases to a large map or string | rejected, ≤300 ms, ≤67 MB | `Value`: **process abort** at the 4 GB cap |
| 1M nested `[` | rejected, <5 ms | **timeout >30 s** |
| 5 MB of unclosed `[` | rejected, 1 ms | **13.6 s, 1.7 GB** |
| 50 MB scalar | rejected, 50 ms | accepted, 117 MB |
| `<<:` merge keys | applied | **silently ignored, zero operations** |

serde_json on 1M nesting levels: the typed path skips it (≤11 ms, ≤1.6 MB) and `Value` rejects it. Non-UTF-8, UTF-16 and NUL gave errors, never a panic. protox-parse rejected 100k nested messages; 1M nested option braces did not overflow. apollo-parser stopped 100k nesting at its limit and returned a partial result. **protox-parse rejects `edition =` files** (tested). Its worst memory case was 100k RPCs: 2.7 MB took 154 MB.

One trap: `DuplicateKeyPolicy::LastWins` raised serde-saphyr's peak on GitHub YAML from 0.8 to 119 MB. Keep the default (`Error`).

## Answer

**Extractor.** Read only the needed fields into lax types that never fail on an unexpected shape. Do not validate, build a generic tree, or follow `$ref` or URLs.

- Detect by content, with `spec.type` as a hint for protobuf and GraphQL. Strip a BOM. Text starting with `{` goes to serde_json first, then YAML.
- OpenAPI/Swagger: method keys under `paths` and `webhooks`. Include 3.2 `query` and `additionalOperations` (from memory, untested).
- AsyncAPI 3: each `operations.*` gives `action` plus the referenced channel's `address` (else its key).
- AsyncAPI 2: keywords are client-side. `publish` means the application **receives**; `subscribe` means it **sends**. Emit the application's action so 2 and 3 read the same.
- gRPC: `package.Service/Method`. GraphQL: extract root Query, Mutation and Subscription fields, honoring `schema {}` and `extend type`. It is cheap, so do not defer it.

**Limits** (per definition, parsed one at a time):

| Limit | Value | Basis |
|---|---|---|
| Bytes, JSON and YAML | 16 MiB | largest real: 14.7 MB |
| Bytes, protobuf | 6 MiB | real 4.1 MB; worst case extrapolates to ~360 MB |
| Bytes, GraphQL | 4 MiB | real 1.6 MB; 2.5 MB synthetic took 56 MB |
| YAML events / nodes | 2,000,000 | ~3x real maximum |
| YAML depth / documents | 64 / 16 | real depth 26 |
| YAML aliases / anchors | 10,000 | real specs tested use none |
| YAML recorded anchor events / bytes | 200,000 / 8 MiB | bomb peak 200 → 45 MB |
| YAML scalar bytes | 16 MiB | real 6.4 MB |
| GraphQL recursion / tokens | 64 / 2,000,000 | |
| Operations kept | 10,000 | real max 1307; proposed, not implemented |

Set serde-saphyr `with_snippet: false`, so errors do not copy definition text into outputs.

**Parse status** (one per API, plus `format`, `operationCount`, short reason):

| Status | Meaning |
|---|---|
| `parsed` | operations extracted |
| `partial` | something skipped: `$ref` path item or channel, inner placeholder, syntax errors recovered, operation cap |
| `no-operations` | recognized, none declared |
| `unresolved-placeholder` | the definition is a `$text`, `$json`, `$yaml`, `$openapi` or `$asyncapi` object, or a bare URL or path |
| `unsupported-format` | unrecognized, AsyncAPI 1, GraphQL introspection JSON, tRPC, protobuf editions |
| `invalid` | syntax or encoding error, duplicate keys, multiple documents |
| `limit-exceeded` | any limit above |
| `missing` | empty or absent |

The spike implements `parsed`, `partial`, `no-operations`, `unresolved-placeholder` and `unsupported-format`; the others are error mapping it does not do, and it reports empty input and bare URLs differently.

**Raw definition: do not keep it.** Store SHA-256, byte size, format, status and operations. Single definitions reach megabytes, dossiers need only operations, and definitions may hold internal hosts or example credentials. The price: a parser fix applies only after re-ingestion, and old snapshots cannot be re-parsed.

## Confidence

High for library rejection and limit behavior that was run. Medium for the limit values: public definitions only, none from the operator's catalog. Low for how Backstage delivers unresolved placeholders (not verified; spike 1 should check). Not fuzzed.

## Effect on the design

1. **Brief §5 conflicts with itself.** A node carries "the original catalog entity", which includes `spec.definition`. Recommendation: replace that field with its hash and size before storing the entity.
2. One lone surrogate escape makes serde_json reject a `Value` or `String` containing it (tested on `Value`). The catalog client must not lose a whole page to one entity: decode entities individually or sanitize.
3. Coverage's "API without a parseable definition" should break down by status.
4. Commit a fixture per status, plus alias-bomb and merge-key cases.
5. protox-parse lacks editions; report it as unsupported until it does.
6. Added after spike 1: Backstage 1.58.0 drops an entity whose `$text` cannot be resolved, so
   `unresolved-placeholder` is expected only from `--from-file` input or other catalog versions.
