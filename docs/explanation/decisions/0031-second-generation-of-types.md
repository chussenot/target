---
title: "ADR 0031: The backend plugin generates its own types from the OpenAPI document"
description: "Decides the open point of change brief §5.1."
audience: contributors
status: proposed
updated: 2026-12-31
---

# ADR 0031: The backend plugin generates its own types from the OpenAPI document

## Context

The frontend plugin generates `src/api/generated/openapi.ts`, 247,144 bytes, types only, and `check` compares it with
`openapi/target.openapi.json`. The backend plugin needs the same types and a different client: another base URL, another
token, a timeout, errors of `@backstage/errors`.

## Decision

Generate a second time, with the same tool and the same two scripts, `types` and `types:check`. The client is one
function over `fetch` typed by the generated paths.

## Alternatives

| Option | Price |
|---|---|
| Second generation (chosen) | A generated file of 247 kB twice in the repository; both compared by `check`, so they cannot differ |
| A shared package | A third workspace package to build, version and publish with both; the frontend changes its imports; what is shared is types only |

## Consequences

- A change of the HTTP API regenerates two files.
- If a third consumer appears, a shared package becomes cheaper: reopen this decision.
