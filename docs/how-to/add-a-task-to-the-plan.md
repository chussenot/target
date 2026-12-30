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
   [`tasks.md`](../../openspec/changes/archive/2026-12-30-target-mvp/tasks.md), under the next free number:

   ```markdown
   - [ ] 5.5 Print the number of excluded types in the coverage summary; verify a test reads the line on `library-pass-through`
   ```

   What follows `; verify ` becomes the acceptance criteria of the bead. Do not skip or reuse a
   number: the queue numbers the tasks of a slice in the order they are created.

2. If behaviour changes, change the spec under `openspec/specs/` in the same
   commit.

3. In [`scripts/beads-from-tasks.py`](../../scripts/beads-from-tasks.py), add the task to
   `BLOCKERS` if another one must end first, and to `SPECS` if it implements a spec other than
   its slice's:

   ```python
   "5.5": ["1.12"],
   ```

4. Check the plan, then make the bead:

   ```bash
   mise run openspec-check
   scripts/beads-from-tasks.py target-mvp
   ```

   The script prints every bead of the plan, the new one included, in about a minute.

5. Check that the bead is there, with the text and the blockers you meant:

   ```bash
   bd show tgt-5.5
   bd blocked
   ```

   ```text
   [P2] tgt-5.5: 5.5 Print the number of excluded types in the coverage summary
     Blocked by 1 open dependencies: [tgt-1.12]
   ```

6. Commit the plan, the script and the export together:

   ```bash
   git add openspec scripts/beads-from-tasks.py .beads/issues.jsonl
   git commit -m "docs(openspec): plan task 5.5"
   ```

## What goes wrong

- **The diff of `issues.jsonl` touches many beads.** The script writes the text of every bead
  again from the plan. It changes no status.
- **The epic of the slice stays closed.** The script does not reopen it:
  `bd update tgt-5 --status open`.
- **A scenario seems to be ignored.** `openspec-check` passes when a scenario has the wrong
  number of `#`, with an `[INFO]` line only. A scenario has four.

A note that is not yet a task needs no line in the plan:
`bd create --title="…" --description="…" --type=task --priority=3`.

Where the plan and the queue are kept:
[Development harness](../reference/harness.md#plan-and-work-items).
