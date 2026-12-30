---
title: Tune the label thresholds
description: Raise the floors or narrow the top percent until each label marks a number of targets you can read.
audience: users, maintainers
status: active
updated: 2026-12-30
---

# Tune the label thresholds

Change how many targets each label marks. The thresholds change no value and no snapshot.

## Before you start

A snapshot of your catalog. The numbers below are from the generated catalog of 10,000
entities, which has 9,066 targets; yours will differ.

## Steps

1. Read the counts under the defaults:

   ```sh
   counts() { target targets --data-dir ./target-data --format json "$@" \
     | jq -r '.data.labelCounts[] | "\(.id)\t\(.targets)"'; }
   counts
   ```

   ```text
   cluster-coupling	13
   cycle-member	25
   fan-in-hub	561
   fan-out-hub	832
   potential-spof	3001
   shared-api	722
   shared-resource	580
   transit-point	454
   ```

2. Raise the floor of "Potential SPOF", the least blast radius (upper bound) it needs:

   | `--potential-spof-floor` | Targets labelled |
   |---:|---:|
   | 5 (default) | 3001 |
   | 50 | 757 |
   | 500 | 128 |

3. Raise the fan floors and narrow the top percent for the rank-based labels:

   ```sh
   counts --fan-in-floor 20 --fan-out-floor 10 --top-percent 1
   ```

   `fan-in-hub` falls to 42, `fan-out-hub` to 0 and `transit-point` to 91. The others keep
   their counts.

4. Give the values you keep to every command, and to `target serve` with the same flags. There
   is no configuration file and no environment variable for them.

## Check it worked

Every output repeats the thresholds it used: "Top percent (p)" and the floors in the header, or
`analysis.thresholds` in JSON.

## What commonly goes wrong

- **The commands and the service disagree.** One of them runs with other flags.
- **`--top-percent` does not move "Potential SPOF".** That label has no rank condition; nor
  have the two shared labels or `cycle-member`. Which threshold acts on which label:
  [Labels](../reference/labels.md).

Why a label is one rule with its evidence, and never a score:
[ADR 0012](../explanation/decisions/0012-ranking-without-score.md).
