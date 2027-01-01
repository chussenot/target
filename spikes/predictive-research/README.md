---
title: Predictive research spike code
description: Disposable code behind the study "Where it can break".
---

Nothing here is production code. `./run.sh` ingests `fixtures/backstage/real-catalog`, asks `target targets` for what TARGET says today, and
writes the one raw output of [the study](../../docs/explanation/studies/where-it-can-break.md). `./run.sh check` does it again and compares the bytes.

`measure.py` reads the edges with the two tables of the impact research, `roles.tsv` and `readings.tsv`, and is checked against its
`exposure.tsv`: the traversal is written a second time, in another language.
