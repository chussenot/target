---
title: Commit and open a pull request
description: Write a commit message the gate accepts, repair one it refuses, and open a draft pull request from the template.
audience: contributors
status: active
updated: 2026-12-30
---

# Commit and open a pull request

## Commit

1. Run [the checks](run-the-checks.md).
2. Test the message before you use it:

   ```bash
   cog verify "docs(how-to): write a page"
   ```

   ```text
   write a page (not committed) - now
   	Author: Claude
   	Type: docs
   	Scope: how-to
   ```

3. Commit one small change, with a message of that form:

   ```text
   <type>(<scope>): <what the change does>

   Why, when the title does not say it.
   ```

   - **Type**: `build`, `chore`, `ci`, `docs`, `feat`, `fix`, `perf`, `refactor`, `revert`,
     `style` or `test`.
   - **Scope**: optional, one word without a space: the crate, page or part that changed. Any
     word is accepted; `git log --format=%s` shows those in use.
   - **A breaking change** has a `!` before the colon: `feat!: …`.
   - Name the bead at the end of the title when there is one: `(tgt-5.4)`.

**Never add a `Co-Authored-By` or any other line that credits an AI tool.** No gate looks for
one: read your message before you commit, above all if a tool wrote it.

## When a message is refused

`mise run commits-check`, and CI on a pull request, check every commit since `main`:

```text
Errored commit: 486b541175d1373967a8f861f359b08f06c44d80 <Claude>
	Commit message: 'Added a file'
	Error: Missing commit type separator `:`
```

- The last commit: `git commit --amend`.
- An older one: `git rebase -i origin/main`, and replace `pick` by `reword` on its line.

The same check refuses an unknown type (``Commit type `wip` not allowed``) and a scope with a
space. It lets `fixup!` commits through: squash them yourself.

## Open the pull request

1. Push your branch:

   ```bash
   git push -u origin <branch>
   ```

2. Open the pull request on GitHub **as a draft**. The form is already filled with
   [the template](../../.github/pull_request_template.md).
3. Fill every section:

   | Section | Write |
   |---|---|
   | Why | the problem, or the bead |
   | What | the change, for someone who has not read the diff |
   | Decisions taken | each choice you made without asking, and its reason in one line; "None" if there was none |
   | Checked | the commands you ran and what they answered |
   | Not checked | what you did not run or could not verify |

4. Wait for the workflows `ci` and `docs`, then ask for a review. Nothing merges by itself.

In a Claude Code cloud session `gh pr create` is refused. Write the description in a file and
use the REST API:

```bash
gh api repos/chussenot/target/pulls -f title='<title>' -f head='<branch>' -f base=main \
  -F draft=true -F body=@<file>
```

What the gate and the workflows run:
[Development harness](../reference/harness.md#commits-and-pull-requests).
