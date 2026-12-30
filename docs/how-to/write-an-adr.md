---
title: Write an ADR
description: Record a decision with its alternatives priced, list it, and get it approved.
audience: contributors, maintainers
status: active
updated: 2026-12-30
---

# Write an ADR

Write one when evidence contradicts [the brief](../explanation/brief.md), or when a choice
would be costly to undo. Do not edit the brief: a conflict with it is a draft ADR.

1. Take the next number, and create `docs/explanation/decisions/NNNN-<slug>.md`:

   ```bash
   ls docs/explanation/decisions
   ```

2. Fill it. The title is the decision itself, not the subject:

   ```markdown
   ---
   title: "ADR NNNN: <the decision>"
   description: "<what it confirms or changes in the brief>"
   audience: contributors
   status: proposed
   updated: <today>
   ---

   # ADR NNNN: <the decision>

   ## Context

   The question, and a link to the evidence.

   ## Decision

   ## Alternatives

   | Option | Price |
   |---|---|
   | <the choice> (chosen) | <what it costs> |
   | <another> | <what it would cost> |

   ## Consequences
   ```

   Price every option, the chosen one included. Keep the quotes: a title holds a colon.
   [ADR 0010](../explanation/decisions/0010-excluded-types-pass-through.md) is a good model.

3. Add a row to the table of [Decisions](../explanation/decisions/index.md), with the status
   `Proposed`, and the page to `nav` in [`mkdocs.yml`](../../mkdocs.yml).

4. Run the gates:

   ```bash
   mise run check-docs
   mise run docs-build
   ```

   A page that is not listed fails the first:

   ```text
   check-docs: docs/explanation/decisions/0017-trial.md is not in mkdocs.yml nav
   ```

5. Commit as `docs(adr): …`, and raise it at the next
   [gate](prepare-a-gate-review.md), or at once if it blocks you.

6. Once the operator approves it, set `status: approved` in the page and `Approved` in the
   table. Then change what follows from it: the
   [architecture](../explanation/architecture.md), the specs, the code.

To change an approved decision without replacing it, add a dated section at its end,
`## Amendment (<occasion>, <date>)`, as
[ADR 0005](../explanation/decisions/0005-snapshot-files.md) does. Leave the text above as it was.

If the evidence is more than a paragraph, [write a study](write-a-study.md) and link it.
