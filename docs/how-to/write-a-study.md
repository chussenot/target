---
title: Write a study
description: Answer one research question with evidence, in two pages, and keep its raw material in the right place.
audience: contributors
status: active
updated: 2026-12-30
---

# Write a study

1. Write the question so that it can be closed: "Which function computes X, and is it
   deterministic?", not "Look at graph libraries".

2. Put any trial code in `spikes/<slug>/`. It is disposable, and never becomes production code.
   Keep large installs and generated data out of the repository.

3. Create `docs/explanation/studies/<slug>.md`, two pages at most, with these sections:

   | Section | Holds |
   |---|---|
   | Question | what is asked, in a sentence or two |
   | Method | what you ran, on what, how to run it again |
   | Evidence | the results, the links and the **exact versions**; what you ran apart from what you only read |
   | Answer | the answer, first sentence first |
   | Confidence | what you could not verify |
   | Effect on the design | what should change; a conflict with the brief goes here, with a recommendation |

   The front matter has `audience: contributors` and `status: complete`.

4. Commit the raw output of a measurement in a directory beside the page, named like it, as
   `performance-baseline/` is. Copy the figures of the page from it.

5. Add the page to the table of [Studies](../explanation/studies/index.md) and to `nav` in
   [`mkdocs.yml`](../../mkdocs.yml).

6. Run `mise run check-docs` and `mise run docs-build`, then commit as `docs(studies): …`.

7. If the answer decides something, [write an ADR](write-an-adr.md) that cites the study. If it
   shows a risk, add it to the [risk register](../explanation/risks.md).

In Claude Code, the [`spike-researcher`](../../.claude/agents/spike-researcher.md) agent does
steps 2 to 5 for one question. It does not commit:

```text
Use the spike-researcher agent to answer: <question>
```

Read its "Evidence" before you rely on its "Answer".
