---
title: Add a task to the plan
description: Write a task in tasks.md, give it its blockers, and create its bead from it.
audience: contributors
status: active
updated: 2026-12-30
---

# Add a task to the plan

The plan is written first, and the bead is made from it.

1. Add a line at the end of its slice in
   [`tasks.md`](../../openspec/changes/experiment-proposals/tasks.md), the plan of the active change, under the next
   free number:

   ```markdown
   - [ ] 6.7 Print the number of unreadable files in the status summary (`execution-results`: "Proposal status command"); verify a test reads the line on `stored`
   ```

   What follows `; verify ` becomes the acceptance criteria of the bead. Name, in parentheses,
   the spec and the requirement the task implements. Do not skip or reuse a number: the queue
   numbers the tasks of a slice in the order they are created.

2. If behaviour changes, change the delta spec of the capability under
   `openspec/changes/experiment-proposals/specs/` in the same commit. `openspec/specs/` is the
   baseline: it changes only when a change is archived.

3. In [`scripts/beads-from-tasks.py`](../../scripts/beads-from-tasks.py), under the change in
   `PLANS`, add the task to `blockers` if another one must end first, and to `specs` if it
   implements a spec other than its slice's:

   ```python
   "6.7": ["6.5"],
   ```

4. Check the plan, then make the bead:

   ```bash
   mise run openspec-check
   scripts/beads-from-tasks.py experiment-proposals
   ```

   The script prints every bead of the plan, the new one included, in about a minute.

5. Check that the bead is there, with the text and the blockers you meant:

   ```bash
   bd show tgt-xp-6.7
   bd blocked
   ```

   ```text
   [P2] tgt-xp-6.7: 6.7 Print the number of unreadable files in the status summary
     Blocked by 1 open dependencies: [tgt-xp-6.5]
   ```

6. Commit the plan, the script and the export together:

   ```bash
   git add openspec scripts/beads-from-tasks.py .beads/issues.jsonl
   git commit -m "docs(openspec): plan task 6.7"
   ```

## What goes wrong

- **The diff of `issues.jsonl` touches many beads.** The script writes the text of every bead
  again from the plan. It changes no status.
- **The epic of the slice stays closed.** The script does not reopen it:
  `bd update tgt-xp-6 --status open`.
- **A scenario seems to be ignored.** `openspec-check` passes when a scenario has the wrong
  number of `#`, with an `[INFO]` line only. A scenario has four.

A note that is not yet a task needs no line in the plan:
`bd create --title="…" --description="…" --type=task --priority=3`.

Where the plan and the queue are kept:
[Development harness](../reference/harness.md#plan-and-work-items).
