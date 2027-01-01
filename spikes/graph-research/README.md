---
title: Graph research spike code
description: Disposable code behind the studies of docs/explanation/brief-graph-research.md.
---

Nothing here is production code, and nothing here changes it: the programs call the released
functions of `target-core` and `target-cli`.

| File | Does |
|---|---|
| `src/main.rs` | `gr facts DATA`: the facts of brief §2.2; `gr phases DATA RUNS THREADS`: time and peak memory of each phase; `gr brandes DATA|spike RUNS`: TARGET's betweenness and the one of the graph engine study on one graph; `gr variants DATA`: the differences between the two, one at a time |
| `src/bin/target-alloc.rs` | the `target` command line, with the allocator this crate was built with |
| `grow.py` | writes `real-catalog` grown to a size, hubs shared between the copies |
| `commands.py` | wall time and peak memory of every command of a `target` binary |
| `src/bin/stability.rs`, `src/bin/evolve.rs` | `stability DATA SEEDS`: margins of the labels; `evolve DATA`: labels that move when nothing changed in production |
| `drafts.py` | what `proposal draft` answers for every labelled target |
| `yaml2json.py` | the entities of a YAML catalog as the JSON the service reads |
| `service.py` | `target serve` on a changing catalog: latency of the routes, duration and peak memory of refreshes, for a binary or in a container with a memory limit |
| `more.py` | `target diff` at scale; the edges by class and kind; the first relation a dossier lists |
| `run.sh` | the command behind every raw output of the studies |

```sh
cargo build --release                      # glibc, the allocator of the system
cargo build --release --features mimalloc  # the same with mimalloc
```
