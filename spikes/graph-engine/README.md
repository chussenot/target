---
title: Graph engine spike code
description: Disposable code behind docs/explanation/studies/graph-engine.md.
---

```sh
cargo test --release                      # tiny graphs, hand-computed answers
cargo run --release --bin determinism     # betweenness bit stability (about 1 min)
cargo run --release --bin depth -- tarjan_scc 50000 --small   # aborts: recursion
cargo run --release --bin bench -- 10000 40000 0.01 heavy
cargo run --release --bin bench -- 50000 200000 0.01 heavy    # several minutes
```
