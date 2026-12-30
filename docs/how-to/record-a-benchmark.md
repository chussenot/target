---
title: Record a benchmark
description: Measure a change of performance against the committed baseline, and record a new baseline.
audience: contributors
status: active
updated: 2026-12-30
---

# Record a benchmark

## Compare a change

1. Close what else runs on the machine: the measures are wall times.
2. Run the benchmark on the commit before your change, then on your change, on the same machine:

   ```bash
   mise run bench > /tmp/before.txt
   mise run bench > /tmp/after.txt
   ```

   To see that it runs before you wait for the full size, make it small. These figures compare
   with nothing:

   ```bash
   mise run bench -- --entities 500 --relations 2000 --runs 1 --requests 5 --whatif-requests 1
   ```

   ```text
   ingest wall_ms=52.2 peak_rss_kb=23384 output_bytes=435
   ```

3. Read the two files side by side:

   ```bash
   diff -y -W 160 /tmp/before.txt /tmp/after.txt
   ```

   One line is one measure, `name key=value …`; the lines of the second catalog start with
   `dense.`. A line that starts with `#` describes the run.

Ignore a difference under 15 %: two runs of the same tree differ by as much on the short
measures. An `output_bytes` that changed is not noise: the output is not the same.

## Record a new baseline

Do it when a change moves the figures on purpose. Nothing in CI compares with the baseline.

1. Commit the change first, so that the baseline names a commit.
2. Run the benchmark with its default sizes over the recorded file:

   ```bash
   mise run bench > docs/explanation/studies/performance-baseline/bench.txt
   ```

   To keep the earlier run as evidence, copy it beside under another name first.

3. Update [Performance baseline](../explanation/studies/performance-baseline.md): the commit,
   the machine and its load, and every figure copied from the file. Never edit the file.
4. Run `mise run demo -- --no-serve`, which reads `bench.txt`, then `mise run docs-build`.
5. Commit the file and the page together.

What each measure is, and how it is taken: the head of
[`bench.rs`](../../crates/target-cli/examples/bench.rs). The task:
[Development harness](../reference/harness.md#tasks).
