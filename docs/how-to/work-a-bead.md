---
title: Work a bead
description: Take a task from the queue, do it, close it, tick it in the plan, and commit the three together.
audience: contributors
status: active
updated: 2026-12-30
---

# Work a bead

A bead is one task of [the plan](../../openspec/changes/experiment-proposals/tasks.md) of the active
change, `experiment-proposals`, under the same number: `tgt-xp-3.4` is its task 3.4. The 49
beads `tgt-1` to `tgt-5.4` are those of the MVP, all closed; its plan is
[archived](../../openspec/changes/archive/2026-12-30-target-mvp/tasks.md). The beads
`tgt-mcp-<task>` are those of [a second open change](../../openspec/changes/agent-tools/tasks.md), `agent-tools`:
the steps are the same, in its own files.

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
   ○ tgt-xp-1 P1 [epic] Slice 1: contract
   ○ tgt-xp-2 P1 [epic] Slice 2: generation
   ○ tgt-xp-3 P1 [epic] Slice 3: Litmus export
   ○ tgt-xp-4 P1 [epic] Slice 4: results and status
   ○ tgt-xp-5 P1 [epic] Slice 5: API and plugin
   ○ tgt-xp-6 P1 [epic] Slice 6: verification
   ○ tgt-xp-3.1 P2 3.1 Vendor the CRD file and the pod-delete fault file of Litmus 3.33.0 with a list of their so ← Slice 3: Litmus export
   ○ tgt-xp-3.2 P2 3.2 Add the harness task that installs the pinned Litmus on the kind cluster, outside `check`: ← Slice 3: Litmus export
   ○ tgt-xp-1.11 P2 1.11 Settle the workspace version against the tags before any artefact carries it: `Cargo.toml` ← Slice 1: contract
   ```

   Take the first task in the order of the plan, here 1.11: the queue is not sorted by it. An
   epic is not work: it holds the tasks of a slice. `tgt-xp-6.6`, the experiment gate, is the
   operator's. Gate 3 approved the change on 2026-12-30: `tgt-xp-1.1`, its record, is closed.

2. Read it, its acceptance criteria above all, and the specs it names:

   ```bash
   bd show <id>
   ```

3. Claim it:

   ```bash
   bd update <id> --claim
   ```

   ```text
   ✓ Updated issue: tgt-xp-1.3 — 1.3 Implement the contract types with closed sections, the YAML and JSON readers with their
   ```

4. Do the work, tests first, and [commit it](commit-and-open-a-pull-request.md) in small
   commits. File what you notice beside the task as a new bead rather than fixing it in
   passing.

5. When the acceptance criteria are met **and** `mise run check` passes, close it:

   ```bash
   bd close <id>
   ```

6. Tick its line in `openspec/changes/experiment-proposals/tasks.md`: `- [ ]` becomes `- [x]`.

7. Commit the export and the plan together:

   ```bash
   git add .beads/issues.jsonl openspec/changes/experiment-proposals/tasks.md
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
