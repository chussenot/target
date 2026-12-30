---
title: Take the data gate
description: Run TARGET on your own catalog for the first time with a read-only token, read the coverage report and the label counts, and record whether the catalog supports the analysis.
audience: users, maintainers
status: active
updated: 2026-12-30
---

# Take the data gate

The one step that needs you and your catalog (bead `tgt-1.12`). In a sparsely filled catalog
a ranking reflects which teams maintain their descriptors, not the architecture: the coverage
report is how you find out, before anyone acts on a target.

The operator of this repository took it on 2026-12-30 and decided to continue:
[Data gate](../explanation/reviews/data-gate.md). Take it again on any other catalog
([risks](../explanation/risks.md), R1 and R2).

## Before you start

The `target` binary on your path ([Install and build](install-and-build.md)), and a machine
that reaches your Backstage backend.

## Steps

1. Create a static token in your Backstage backend, restricted to `catalog.entity.read`.
   The configuration to write: [Ingest a catalog from Backstage](ingest-from-backstage.md#steps),
   steps 1 to 3.
2. Run, from a machine that reaches the backend, with the token in the environment and never
   on the command line:

   ```sh
   read -rs TARGET_CATALOG_TOKEN && export TARGET_CATALOG_TOKEN
   target ingest --catalog-url https://backstage.example.com --data-dir ./target-data
   target coverage --data-dir ./target-data --format md > coverage.md
   ```

   Both commands only read the catalog. The token is never printed and never stored.
3. Read `coverage.md` and share it if you want the thresholds reviewed against it. It holds
   entity names and owners: treat it as internal. What to look at first in the report:
   [Read a coverage report](read-a-coverage-report.md).
4. Look at how many targets carry each label before anyone reads a label as a finding:

   ```sh
   target targets --data-dir ./target-data --format md | sed -n '/^## Labels/,/^## /p'
   ```

   The default thresholds were never set against a real catalog. On the generated catalog of
   10,000 entities they label 3,001 of 9,066 targets "Potential SPOF", 832 `fan-out-hub` and
   561 `fan-in-hub`: the floor of "Potential SPOF" is an absolute 5, with no rank condition,
   and tied values share a rank. A label carried by a third of the catalog says little. Raise
   the floors (`--potential-spof-floor`, `--fan-in-floor`, `--fan-out-floor`) or lower
   `--top-percent` until the counts are ones you can read; they are configuration and change
   no snapshot: [Tune the label thresholds](tune-label-thresholds.md). A rank condition on "Potential SPOF" would change the rule of the label: that
   is a decision for an ADR and was not taken ([R9](../explanation/risks.md)).
5. Record the decision in `docs/explanation/reviews/data-gate.md`: continue, continue with a
   narrower scope, or fix the catalog first. The page needs the front matter and the
   navigation entry every page has: [Write documentation](write-documentation.md).
