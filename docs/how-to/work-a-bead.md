---
title: Work a bead
description: Take a task from the queue, do it, close it, tick it in the plan, and commit the three together.
audience: contributors
status: active
updated: 2026-12-30
---

# Work a bead

A bead is one task of [the plan](../../openspec/changes/archive/2026-12-30-target-mvp/tasks.md), under the same
number: `tgt-1.12` is task 1.12.

## Before you start

`bd ready` must answer. On a new clone it says `no beads database found`: run `bd bootstrap`,
never the `bd init` it suggests
([Set up a development environment](set-up-a-development-environment.md)).

## Steps

1. List what nothing blocks:

   ```bash
   bd ready
   ```

   ```text
   ○ tgt-1 P1 [epic] Slice 1: ingest and coverage
   ○ tgt-1.12 P2 1.12 Data gate, for the operator: run `target ingest` and `target coverage` on the real catalog ← Slice 1: ingest and coverage
   ```

   Take the first task in the order of the plan. An epic is not work: it holds the tasks of
   a slice. `tgt-1.12` is the operator's.

2. Read it, its acceptance criteria above all, and the specs it names:

   ```bash
   bd show <id>
   ```

3. Claim it:

   ```bash
   bd update <id> --claim
   ```

   ```text
   ✓ Updated issue: tgt-5.5 — 5.5 Print the number of excluded types in the coverage summary
   ```

4. Do the work, tests first, and [commit it](commit-and-open-a-pull-request.md) in small
   commits. File what you notice beside the task as a new bead rather than fixing it in
   passing.

5. When the acceptance criteria are met **and** `mise run check` passes, close it:

   ```bash
   bd close <id>
   ```

6. Tick its line in `openspec/changes/archive/2026-12-30-target-mvp/tasks.md`: `- [ ]` becomes `- [x]`.

7. Commit the export and the plan together:

   ```bash
   git add .beads/issues.jsonl openspec/changes/archive/2026-12-30-target-mvp/tasks.md
   git commit -m "chore(beads): close <id>"
   ```

8. At the end of the session, update [Status](../reference/status.md).

## Check it worked

`bd list --status=in_progress` no longer shows the bead, and `git status` is clean.

## What goes wrong

- **`.beads/issues.jsonl` is staged and you did not stage it.** `bd` exports the queue after
  every write and stages the file. Commit it with the work it belongs to: it is how other
  clones get the queue.
- **You cannot finish.** `bd unclaim <id>` gives the bead back.
- **`has permissions 0755`.** Run `chmod 700 .beads`.

In Claude Code, the [`bead-implementer`](../../.claude/agents/bead-implementer.md) agent does
step 4 for one bead. It neither closes nor ticks: you do, after reading its report.

To add work: [Add a task to the plan](add-a-task-to-the-plan.md).
