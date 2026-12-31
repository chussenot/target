---
title: "ADR 0028: A package travels over GET as one JSON document of files and hashes, and the plugin gets a section, not a third view"
description: "Decides how the routes of change brief §10 return a proposal, a package and a refusal, adds two exceptions to the response envelope, and keeps ADR 0007."
audience: contributors
status: approved
updated: 2026-12-31
---

# ADR 0028: A package travels over GET as one JSON document of files and hashes, and the plugin gets a section, not a third view

## Context

[Change brief](../brief-experiment-proposals.md) §10 sketches four routes and an Experiments
section in the dossier panel, with a preview of the Litmus resources and a download. It asks
that a third view be proposed only if the section is not enough
([ADR 0007](0007-two-views.md)). Every response of the service carries an envelope of
`snapshot` and `analysis` ([architecture](../architecture.md#7-api-contract)).

Evidence: [Workload hints and downloads](../studies/workload-hints-and-downloads.md),
question 14, run against the proxy router of Backstage 1.58.0 with a stand-in auth service.

- Bodies cross the proxy byte for byte, with `Content-Type` and `Content-Length`.
- `Content-Disposition` is removed unless the proxy endpoint lists it in `allowedHeaders`.
- A request without the bearer token gets 401: a plain link cannot download anything. The
  plugin must fetch through `fetchApi` and save a `Blob`.
- The lock has no archive crate, and an archive is byte-identical only with fixed times,
  owners, modes and order.

Run since: the routes, and a download in Chromium through the proxy, by the browser test of task 5.9.

## Decision

**Routes**, all `GET`, following the existing conventions (refs in the query, RFC 9457
problems, `404` for an unknown id or ref, `400` for an invalid parameter):

| Route | Returns | Envelope |
|---|---|---|
| `/api/v1/proposals` `?ref=` | the stored proposals, each with its computed status ([ADR 0021](0021-lifecycle-computed-id-and-digest.md)), and the files that could not be read | yes: the status depends on the snapshot |
| `/api/v1/proposal` `?id=` | one stored proposal and its status | yes |
| `/api/v1/proposal` `?ref=&label=` | a draft, or a refusal | yes |
| `/api/v1/proposal` `…&format=yaml` | the YAML of the proposal alone, with the snapshot id in `X-Target-Snapshot`, as the Markdown dossier does. The Backstage proxy removes that header: the plugin does not read it, and takes the snapshot id from the origin of the proposal. A refused draft is answered as JSON whatever the format asked (Gate 3, decision 16) | none |
| `/api/v1/proposal/package` `?id=` | the package of a complete stored proposal, or a refusal | **none** |
| `/api/v1/results` `?proposal=` | the results that name this id | **none** |

**The package is one JSON document**: proposal id and digest, tool version, Litmus version,
and `files`, each with its path in the package, its SHA-256 and its text. It is what `package.json` lists,
with the contents. The plugin previews the files from it and saves each through a `Blob`,
named from the document. The proxy configuration does not change. The directory on disk is
what `target proposal export -o <dir>` writes; the service builds no archive.

**Two exceptions join the three of the envelope rule.** A package is a function of a
proposal and of the export configuration, and results are a function of files: neither
depends on a snapshot or on the analysis, so neither carries `snapshot` and `analysis`. Both
carry `toolVersion`.

**A refusal is an answer, not an error.** A draft that is refused (brief §4.4) and a package
that is refused (§8) return `200` with a body tagged as a refusal: a stable reason id, the
reason in words, and what it concerns. A problem document stays for a request that could not
be understood or an id that does not exist.

**The service exports with the operator's allow-list.** A request cannot name an
environment or widen the list
([ADR 0023](0023-inert-export-without-owner-opt-in.md)).

**No third view.** The Experiments section lives in the dossier panel of the Targets view:
the draft with each field's source, what is missing, the stored proposals of the target with
their status, the YAML to copy, the preview of the package, the downloads, the results. ADR
0007 stands. A list of every stored proposal is not proposed at this gate: `GET
/api/v1/proposals` and `target proposal status` give it to whoever needs it before the
section has been used.

## Alternatives

| Option | Price |
|---|---|
| One JSON document of files (chosen) | Several files to save one by one in the browser, or a zip library in the plugin later. The file texts travel inside JSON strings: a consumer with curl needs jq to get a manifest out |
| A YAML text per file, one route each | The simplest body. One route per file of a package whose file list may change, and the hashes travel separately from what they hash |
| A tar or zip built by the service | One click, one file. A new archive crate, determinism to engineer, `Content-Disposition` to allow in every operator's proxy configuration, and the plugin cannot preview what it downloads without unpacking it |
| Refusals as `409` or `422` problem documents | The status code says "no". A refusal is the documented outcome for most labels and most stored proposals; clients would handle the normal case in their error path, and the typed reason would sit in an extension field |
| A third view listing all proposals | Proposals found without knowing a target. Amends ADR 0007 before anyone has used the section, and a third page to maintain |

## Consequences

- `architecture.md` §7 lists five exceptions to the envelope.
- A draft is computed on request for one target, from the whole dossier in memory, not from
  the bounded one the dossier route returns. No route drafts in bulk (brief §4.5).
- An edge has no dossier, and `proposal draft` takes an entity ref. So that the refusal for
  an edge (brief §4.4, acceptance point 2) can be asked for, the command and the route also
  accept an edge id and always answer the typed refusal. This adds a parameter to the sketch
  of §10.
- On the command line a refused draft is the answer of the command, and a refused export
  writes nothing. Their exit statuses are settled in the spec, within
  [the three that exist](../../reference/exit-status.md).
- The OpenAPI document describes the proposal with the spliced schema of
  [ADR 0019](0019-rust-types-are-the-schema.md); the routes follow
  [Change the HTTP API](../../how-to/change-the-http-api.md).
