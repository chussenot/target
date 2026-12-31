---
title: Write documentation
description: "Add or change a documentation page: pick the Diátaxis section, write the front matter, register it in the navigation, run the gates, publish."
audience: contributors
status: active
updated: 2026-12-31
---

# Write documentation

All documentation lives in `docs/`, sorted on the four [Diátaxis](https://diataxis.fr/)
sections. The site is built with MkDocs and the Material theme.

## 1. Pick the section

A page answers exactly one kind of question:

| Section | The reader asks | Write |
|---|---|---|
| `docs/tutorials/` | "I am new: walk me through it" | numbered steps, a result to check at each, no theory |
| `docs/how-to/` | "How do I do this?" | the steps for one task, for a reader who already decided |
| `docs/reference/` | "What are the facts?" | one entry per thing, a repeatable shape, no argument |
| `docs/explanation/` | "Why is it like this?" | the trade-off, the rejected alternative, the evidence |

When a change needs two kinds of content, write two pages and link them. The
[docs-curator agent](#let-the-docs-curator-agent-do-it) applies the same rules.

## 2. Write the front matter

The title is the H1 of the page. Every page, and `README.md`, opens with:

```yaml
---
title: Take the data gate
description: One sentence saying what the page gives the reader.
audience: users
status: active
updated: 2026-12-31
---
```

`audience` is who the page is for: `users`, `contributors`, `maintainers` or
`everyone`, or a comma-separated list of them. `updated` is the day of the last change.
`status` is one of:

| `status` | For |
|---|---|
| `active` | a page kept in step with the code: most of them |
| `proposed` | a draft [ADR](write-an-adr.md) |
| `approved` | an ADR, the architecture or a packet the operator approved |
| `complete` | a finished [study](write-a-study.md) |

A gate packet may state its own outcome instead.

The gate asks for `title`, `description` and `audience`, as plain strings in valid YAML. **Quote
a value that holds a colon followed by a space**, or the site prints the front matter as text:
`title: "ADR 0010: excluded types pass through"`.

Markdown outside `docs/` (a package's `README.md`, an agent role under `.claude/agents/`)
needs `title` and `description` only; an agent role has `name` in place of `title`.

## 3. Register the page

Add it to `nav` in [`mkdocs.yml`](../../mkdocs.yml), under its section and its group, and link it
from the section's `index.md`, in the same place.

## 4. Run the gates

```bash
mise run check-docs   # front matter, sections, nav <-> files
mise run docs-build   # strict build: dead links and stale anchors fail
mise run docs-serve   # optional: preview at http://127.0.0.1:8000/target/
```

Links between pages are relative (`../reference/cli.md#exit-status`) so they work on
GitHub too. A link to a file outside `docs/` (`../../mise.toml`) is rewritten to the
file on GitHub when the site is built.

`docs-build` is not part of `mise run check`: the first run asks PyPI for the theme. The
workflow `docs.yml` runs both gates on every pull request.

## What stays outside `docs/`

Markdown that describes one directory stays in it, and is linked from the section index it
would belong to: [`fixtures/README.md`](../../fixtures/README.md),
[`plugins/backstage-plugin-target/README.md`](../../plugins/backstage-plugin-target/README.md),
[`plugins/backstage-plugin-target-backend/README.md`](../../plugins/backstage-plugin-target-backend/README.md),
`spikes/graph-engine/README.md`. So does what a tool owns: `openspec/` (the specifications and the plan,
owned by the OpenSpec workflow), `.beads/`, `.claude/` (agent roles and skills), `CLAUDE.md`
and the golden dossiers under `fixtures/backstage/*/golden/`, which are test data.

[`README.md`](../../README.md) says what TARGET is and is not, why it exists, its status and
where the documentation is. Command syntax, options, installation and deployment steps belong
here, in `docs/`.

Every key and check of the gate: [Development harness](../reference/harness.md#tasks),
`check-docs`.

## Let the docs-curator agent do it

In Claude Code, after a change a reader could notice:

```text
Use the docs-curator agent to bring the documentation in step with this change.
```

The agent ([`.claude/agents/docs-curator.md`](../../.claude/agents/docs-curator.md))
decides whether anything needs documenting, places it in the right section, keeps
front matter and navigation consistent, and runs both gates.

## Publishing

`.github/workflows/docs.yml` runs both gates on every pull request, and on `main`
builds the site and deploys it to GitHub Pages at
<https://chussenot.github.io/target/>.

Until Pages is enabled, the workflow builds the site, publishes nothing and says so in
a warning on the run. Pages must be enabled once, by a repository admin: **Settings → Pages → Build and
deployment → Source: GitHub Actions**. On a private repository this needs a paid
GitHub plan, and the published site is public unless the organisation uses
GitHub Enterprise Cloud's private Pages.
