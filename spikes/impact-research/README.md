---
title: Impact research spike code
description: Disposable code behind the three linked studies of docs/explanation/brief-impact-research.md.
---

Nothing here is production code, and nothing here changes it: the programs call the released functions of
`target-core` and `target-cli`.

```sh
./run.sh chain  # from the fixture to exposure.tsv and impact.tsv, and every raw output of the studies
./run.sh check  # the same, elsewhere, compared byte for byte with what is committed
```

One file is written by hand: `docs/explanation/studies/what-a-dependency-means/roles.tsv`.

| File | Does |
|---|---|
| `run.sh` | the chain, and the command behind every raw output |
| `tables.py` | the rules that read a family of edges, and the other tables of roles they are compared with |
| `src/catalog.rs` | the snapshot, the two tables, the one traversal |
| `src/chain.rs` | the scenarios, the oracle, `exposure.tsv`, then `impact.tsv` from it |
| `src/inventory.rs` | §3.3 of the brief, computed again |
| `src/measure.rs` | the other questions of the studies |
| `levels.py` | counts over the two hand-overs |
| `own_domain.py` | the Resources that declare a domain of their own |
