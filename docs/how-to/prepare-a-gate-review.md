---
title: Prepare a gate review
description: Have the work reviewed independently, write the packet, and stop for the operator.
audience: contributors, maintainers
status: active
updated: 2026-12-30
---

# Prepare a gate review

A gate is where the work stops for the operator ([brief](../explanation/brief.md) §12.2).

1. Finish and commit the work, and run `mise run check`. Note every other command you ran and
   its result: the packet needs them.

2. Get an independent review from someone who wrote none of it. In Claude Code:

   ```text
   Use the gate-reviewer agent to review <the deliverables> against the brief.
   ```

   The [`gate-reviewer`](../../.claude/agents/gate-reviewer.md) agent starts without your
   context and edits nothing. It returns findings ranked `blocker`, `major` and `minor`.

3. Resolve each finding, or decide not to and say why. Commit each resolution on its own, so
   that the packet can cite it.

4. Write the packet, `docs/explanation/reviews/gate-<n>.md`, with `audience: maintainers`:

   | Section | Holds |
   |---|---|
   | Decisions | what needs a human call, ranked, each with your recommendation |
   | Departures from the brief | what differs, and why |
   | Open risks | with links to the [risk register](../explanation/risks.md) |
   | Independent review | every finding, with its resolution and commit, or why it was left |
   | Verified, not verified | the commands and their results; what nobody checked |

   Say whether the reviewer saw the resolutions. If not, they are not reviewed.

5. Add the page to the table of [Gate reviews](../explanation/reviews/index.md) and to `nav` in
   [`mkdocs.yml`](../../mkdocs.yml), then run `mise run check-docs` and `mise run docs-build`.

6. Update [Status](../reference/status.md), commit as `docs(reviews): …`, and **stop**. The
   next stage starts when the operator has answered.

7. Record the answer at the top of the packet. After that the packet is a record of its day:
   repair its links, never its findings.

[Gate 1](../explanation/reviews/gate-1.md) is a packet with its answer.

The data gate has its own steps: [Take the data gate](take-the-data-gate.md).
