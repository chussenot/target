"""Disposable. What of the declared graph is needed to predict, and what is left to predict.

measure.py SNAPSHOT.json TARGETS.json   every table of the study, on stdout. Same input, same bytes.
Edge u -> v: u requires v. `hit(v)`: everything that reaches v, an upper bound over what is declared.
"""
import collections
import json
import multiprocessing
import random
import sys

STUDIES = "../../docs/explanation/studies/"
rows = lambda f: [l.rstrip("\n").split("\t") for l in open(STUDIES + f)][1:]
short = lambda i: i.rsplit("/", 1)[1]

content = json.load(open(sys.argv[1]))["content"]
DEP = {"technical", "infrastructure", "api-consumption", "api-provision"}
node = {n["id"]: n for n in content["nodes"]}
role = {(r[0], r[1]): r[2] for r in rows("what-a-dependency-means/roles.tsv")}
reading = {tuple(r[:4]): r[4] for r in rows("what-a-dependency-means/readings.tsv")}
ROLE = {}
for i, n in node.items():
    if n["kind"] in ("component", "api", "resource"):
        ROLE[i] = role[(n["kind"], n.get("type") or "-")]
counts = lambda i: ROLE[i] in ("runtime", "unknown")

pairs = {}  # (u, v) -> best reading of its edges
RANK = {"does-not-carry": 0, "unknown": 1, "carries": 2}
for e in content["edges"]:
    if e["class"] in DEP and e["source"] != e["target"]:
        k = (e["source"], e["target"])
        r = reading[(node[k[0]]["kind"], ROLE[k[0]], e["class"], ROLE[k[1]])]
        if RANK[r] >= RANK.get(pairs.get(k), -1):
            pairs[k] = r


def adj(edges, flip=False):
    out = collections.defaultdict(list)
    for u, v in edges:
        out[u if flip else v].append(v if flip else u)
    return out


def reach(start, a):
    seen, todo = {start}, [start]
    while todo:
        for u in a.get(todo.pop(), ()):
            if u not in seen:
                seen.add(u)
                todo.append(u)
    seen.discard(start)
    return seen


def hits(edges):
    """{v: who is hit}, for every v that serves, or may, and hits somebody that does."""
    a = adj(edges)
    out = {}
    for v in ROLE:
        if counts(v) and v in a:
            h = frozenset(u for u in reach(v, a) if counts(u))
            if h:
                out[v] = h
    return out


total = lambda h: sum(map(len, h.values()))
pct = lambda a, b: f"{100 * a / b:.0f}%" if b else "-"
sure = {k for k, r in pairs.items() if r == "carries"}
maybe = {k for k, r in pairs.items() if r != "does-not-carry"}

print("## oracle: the exposures of study 2 (`exposure.tsv`), target by target")
for name, edges in (("with-unknown", maybe), ("carries", sure)):
    mine = hits(edges)
    got = {}
    for r in rows("what-an-outage-exposes/exposure.tsv"):
        if r[0] in "ABC" and r[3] in ("runtime", "unknown") and r[4] == name and int(r[6]) + int(r[7]):
            got[r[1]] = int(r[6]) + int(r[7])
    same = {short(v): len(h) for v, h in mine.items()}
    bad = [v for v in got if got[v] != same.get(v)]
    print(f"{name}\ttargets {len(got)}\tdifferent {len(bad)}\tonly here {len(set(same) - set(got))}\texposures {total(mine)}")

# ---------------------------------------------------------------- 1. reduction
print("\n## 1. reduction: what a prediction needs (edges that carry)")


def scc(nodes, a):
    """Tarjan, iterative."""
    index, low, on, stack, comp, n = {}, {}, set(), [], {}, 0
    for root in nodes:
        if root in index:
            continue
        work = [(root, iter(a.get(root, ())))]
        index[root] = low[root] = n
        n += 1
        stack.append(root), on.add(root)
        while work:
            v, it = work[-1]
            for w in it:
                if w not in index:
                    index[w] = low[w] = n
                    n += 1
                    stack.append(w), on.add(w)
                    work.append((w, iter(a.get(w, ()))))
                    break
                if w in on:
                    low[v] = min(low[v], index[w])
            else:
                work.pop()
                if work:
                    low[work[-1][0]] = min(low[work[-1][0]], low[v])
                if low[v] == index[v]:
                    while True:
                        w = stack.pop()
                        on.discard(w)
                        comp[w] = v
                        if w == v:
                            break
    return comp


def reduce(edges):
    """Exact: classes of nodes that are hit by the same failures and hit the same nodes."""
    steps = []
    ns = sorted({x for e in edges for x in e})
    steps.append(("entities with an edge that carries", len(ns), len(edges)))
    comp = scc(ns, adj(edges, True))
    dag = {(comp[u], comp[v]) for u, v in edges if comp[u] != comp[v]}
    cs = sorted(set(comp.values()))
    steps.append(("cycles as one node", len(cs), len(dag)))
    up, down = adj(dag), adj(dag, True)
    anc = {c: frozenset(reach(c, up)) for c in cs}
    des = {c: frozenset(reach(c, down)) for c in cs}
    groups = collections.defaultdict(list)
    for c in cs:
        groups[(anc[c], des[c])].append(c)
    cls = {c: g[0] for g in groups.values() for c in g}
    q = {(cls[u], cls[v]) for u, v in dag}
    steps.append(("same requirements and same dependents as one node", len(groups), len(q)))
    qdown = adj(q, True)
    keep = {(u, v) for u, v in q if not any(v in reach(w, qdown) for w in qdown[u] if w != v)}
    steps.append(("edges implied by others left out", len(groups), len(keep)))
    return steps, comp, cls, keep


print("step\tnodes\tedges")
print(f"entities of a kind that can have a dependency\t{len(ROLE)}\t{len(pairs)}")
serving = sure
steps, comp, cls, keep = reduce(serving)
for s in steps:
    print(*s, sep="\t")
# exactness: unfold the reduced graph and compare every prediction
members = collections.defaultdict(list)
for x, c in comp.items():
    members[cls[c]].append(x)
H = hits(serving)
up = adj(keep)
bad = 0
for v, h in H.items():
    k = cls[comp[v]]
    out = {x for c in reach(k, up) for x in members[c]} | {x for x in members[k] if comp[x] == comp[v] and x != v}
    bad += {x for x in out if counts(x)} != set(h)
print(f"predictions compared\t{len(H)}\tdifferent\t{bad}")
distinct = collections.Counter(H.values())
print(f"targets that hit somebody\t{len(H)}\tdistinct answers\t{len(distinct)}\ttargets that share theirs\t{sum(n for n in distinct.values() if n > 1)}")
big = [v for v in H if len(H[v]) > 5]
print(f"of more than 5\t{len(big)}\tdistinct answers\t{len({H[v] for v in big})}")

# ---------------------------------------------------------------- 2. which level is predictable
print("\n## 2. what survives when the catalog is wrong (edges that carry, mean of 60 draws)")
domain = {n["id"]: n.get("domain") for n in content["nodes"]}
system = {n["id"]: n.get("system") for n in content["nodes"]}
upper = {e["source"]: e["target"] for e in content["edges"]
         if e["class"] == "containment" and e["source"].startswith("domain:") and e["target"].startswith("domain:")}
team = {n["id"]: n.get("owner") for n in content["nodes"]}
LEVELS = {
    "entity": lambda x: x,
    "owner": lambda x: team.get(x),
    "system": lambda x: system.get(x),
    "lower domain": lambda x: domain.get(x),
    "upper domain": lambda x: upper.get(domain.get(x)),
}
lift = lambda h, f: frozenset(filter(None, map(f, h)))
watch = sorted(big)
top = lambda h, n: set(sorted(h, key=lambda v: (-len(h[v]), v))[:n])


def draws(name, edges, drop, n=60):
    """Hide each edge with probability `drop`. Read one way: an edge is declared and does not carry.
    Read the other: the fuller graph is the truth and the catalog forgot the edge."""
    rng = random.Random(1)
    edges = sorted(edges)
    keepv = collections.defaultdict(float)
    full = collections.defaultdict(float)
    tops = {10: 0, 50: 0}
    for _ in range(n):
        h = hits([e for e in edges if rng.random() >= drop])
        for l, f in LEVELS.items():
            a = b = ok = 0
            for v in watch:
                want, have = lift(H[v], f), lift(h.get(v, ()), f)
                a += len(have)
                b += len(want)
                ok += want == have
            keepv[l] += a / b
            full[l] += ok / len(watch)
        for k in tops:
            tops[k] += len(top(h, k) & top(H, k)) / k
    for l in LEVELS:
        print(f"{name}\t{l}\t{keepv[l] / n:.0%}\t{full[l] / n:.0%}")
    print(f"{name}\tfirst 10 kept {tops[10] / n:.0%}, first 50 kept {tops[50] / n:.0%}")


print(f"targets watched: {len(watch)}, those that hit more than 5")
print("edges hidden\tlevel\tnamed items kept\ttargets with the exact same answer")
for d in (0.05, 0.1, 0.3):
    draws(f"{d:.0%}", serving, d)
print("level\tmedian number of items named, over the targets watched")
for l, f in LEVELS.items():
    s = sorted(len(lift(H[v], f)) for v in watch)
    print(f"{l}\t{s[len(s) // 2]}\tmost {s[-1]}")

# ---------------------------------------------------------------- 3. where it can break
print("\n## 3. where it can break, and where that hurts (edges that carry)")
down = adj(serving, True)
need = {u: {x for x in reach(u, down) if counts(x)} for u in ROLE if counts(u) and u in down}
print("most requirements: whoever requires the most is hit first, if every entity fails as often as another")
print("entity\ttype\trequires\tdirectly\thits\tlower domain")
for u in sorted(need, key=lambda u: (-len(need[u]), u))[:10]:
    print(short(u), node[u].get("type"), len(need[u]), len(down[u]), len(H.get(u, ())), short(domain[u]) if domain.get(u) else "-", sep="\t")
ks = sorted(len(n) for n in need.values())
print(f"entities with a requirement {len(ks)}: median {ks[len(ks) // 2]}, 90% {ks[9 * len(ks) // 10]}, most {ks[-1]}")
for p in (0.001, 0.01):
    f = lambda k: 1 - (1 - p) ** (k + 1)
    print(f"if each fails with probability {p}: one of median {f(ks[len(ks) // 2]):.3f}, one of most {f(ks[-1]):.3f}, one with none {p}")

# ---------------------------------------------------------------- 4. how far a prediction holds
print("\n## 4. how far a prediction holds (edges that carry)")
up_all = adj(serving)


def steps_from(v, a=up_all):
    """Shortest chain from each thing hit to v. Crossing a library is a step too."""
    d, todo = {v: 0}, collections.deque([v])
    while todo:
        x = todo.popleft()
        for u in a.get(x, ()):
            if u not in d:
                d[u] = d[x] + 1
                todo.append(u)
    return {u: n for u, n in d.items() if n and counts(u)}


DIST = {v: steps_from(v) for v in H}
far = collections.Counter(n for d in DIST.values() for n in d.values())
c = 0
print("steps\tpredictions\tshare so far\tstill true if each link carries 9 times in 10\t7 in 10\t5 in 10 (along the shortest chain only)")
for n in sorted(far):
    c += far[n]
    print(n, far[n], pct(c, total(H)), *(f"{q ** n:.0%}" for q in (0.9, 0.7, 0.5)), sep="\t")


def cascade(q, n=300):
    """Each edge carries with probability q, drawn once per draw: the share of draws where `v hits w`."""
    rng, es, hit = random.Random(2), sorted(serving), {v: collections.Counter() for v in H}
    for _ in range(n):
        for v, h in hits([e for e in es if rng.random() < q]).items():
            hit[v].update(h)
    return {v: {w: k / n for w, k in c.items()} for v, c in hit.items()}


first = lambda score, n: [v for v in sorted(score, key=lambda v: (-score[v], v))[:n]]
size = {v: len(h) for v, h in H.items()}
near = {v: sum(n == 1 for n in d.values()) for v, d in DIST.items()}
two = {v: sum(n <= 2 for n in d.values()) for v, d in DIST.items()}
print("\nif every edge carries with the same probability q (an assumption: nothing measured it)")
print("q\texpected hits / upper bound\tpredictions above 1 in 2\tof them within 1 step\twithin 2\twithin 3"
      "\tfirst 20 by expected hits also in first 20 by: blast radius (an upper bound)\tdirect\twithin 2 steps")
P = {}
for q in (0.9, 0.7, 0.5):
    P[q] = cascade(q)
    exp = {v: sum(c.values()) for v, c in P[q].items()}
    likely = [(v, w) for v, c in P[q].items() for w, p in c.items() if p > 0.5]
    w = [pct(sum(DIST[v][x] <= n for v, x in likely), len(likely)) for n in (1, 2, 3)]
    same = [len(set(first(exp, 20)) & set(first(s, 20))) for s in (size, near, two)]
    print(q, pct(sum(exp.values()), total(H)), len(likely), *w, *same, sep="\t")
exp = {q: {v: sum(c.values()) for v, c in P[q].items()} for q in P}
firm = [v for v in first(exp[0.7], 20) if all(v in first(exp[q], 20) for q in P)]
print(f"\nin the first 20 whatever q is among the three: {len(firm)}")
print("target\tkind\ttype\tblast radius (an upper bound)\tdirect\twithin 2\texpected hits at 0.9\t0.7\t0.5\tlower domain")
for v in firm:
    print(short(v), node[v]["kind"], node[v].get("type"), size[v], near[v], two[v], *(f"{exp[q][v]:.0f}" for q in P),
          short(domain[v]) if domain.get(v) else "-", sep="\t")
frag = {q: collections.Counter() for q in P}
for q in P:
    for v, c in P[q].items():
        for w, p in c.items():
            frag[q][w] += p
firm = [w for w in first(frag[0.7], 20) if all(w in first(frag[q], 20) for q in P)]
print(f"\nmost likely to be hit by somebody else's failure, in the first 20 whatever q is: {len(firm)}")
print("entity\tkind\ttype\trequires\tdirectly\texpected at 0.9\t0.7\t0.5\tlower domain")
for w in firm:
    print(short(w), node[w]["kind"], node[w].get("type"), len(need[w]), len(down[w]), *(f"{frag[q][w]:.0f}" for q in P),
          short(domain[w]) if domain.get(w) else "-", sep="\t")

print("\nis a wider level a prediction, or a truism? targets that hit more than 5")
for l in ("owner", "system", "lower domain", "upper domain"):
    f = LEVELS[l]
    own = sum(lift(H[v], f) <= {f(v)} for v in watch)
    print(f"{l}\tnames nothing but the target's own: {own} of {len(watch)}")

# ---------------------------------------------------------------- 5. which experiments teach the most
print("\n## 5. which faults teach the most")
print("A fault on v shows, for each direct dependent, whether that edge carries. `rests on v`: the predictions that")
print("fall if none of them does. A prediction is put to the test when it rests on a target that was broken.")
edges = sorted(serving)
pred = {(v, w) for v, h in H.items() for w in h}
falls = {v: None for _, v in edges}


def greedy(pool, k, falls):
    done, out = set(), []
    for _ in range(k):
        best = min(pool, key=lambda v: (-len(falls[v] - done), v))
        new = len(falls[best] - done)
        done |= falls[best]
        out.append((best, new, len(done)))
    return out


def after(order, k):
    return pct(len(set().union(*(falls[v] for v in order[:k]))), len(pred))


# One fault, one workload: a Component and the APIs that it alone provides.
providers = collections.defaultdict(set)
for u, v in edges:
    if node[u]["kind"] == "api" and node[v]["kind"] == "component":
        providers[u].add(v)
unit = {v: next(iter(providers[v])) if len(providers.get(v, ())) == 1 else v for v in falls}


def by_unit(graph_edges, h):
    """What rests on each workload, and the edges that leave it untested if it is not broken."""
    shown = collections.defaultdict(set)
    for u, v in graph_edges:
        if unit.get(v, v) != u:  # that an API needs its one provider is not a question
            shown[unit.get(v, v)].add((u, v))
    out = {}
    for k, es in shown.items():
        left = hits([e for e in graph_edges if e not in es])
        out[k] = {(x, w) for x in h for w in h[x] - left.get(x, frozenset())}
    return shown, {k: p for k, p in out.items() if p}


shown, falls = by_unit(edges, H)
today = json.load(open(sys.argv[2]))["data"]["targets"]  # what TARGET says today
asked = {t["ref"]: t for t in today}


def units(order):
    seen = []
    for v in order:
        k = unit.get(v, v)
        if k in falls and k not in seen:
            seen.append(k)
    return seen


orders = {
    "blast radius today": units(t["ref"] for t in sorted(today, key=lambda t: (-t["blastRadius"]["count"], t["ref"]))),
    "blast radius, edges that carry": units(first(size, len(size))),
    "fan-in today": units(t["ref"] for t in sorted(today, key=lambda t: (-t["fanIn"]["direct"], t["ref"]))),
    "betweenness today": units(t["ref"] for t in sorted(today, key=lambda t: (-t["betweenness"]["value"], t["ref"]))),
    "betweenness today, components": units(t["ref"] for t in sorted(today, key=lambda t: (-t["betweenness"]["value"], t["ref"])) if t["kind"] == "component"),
    "what rests on it": sorted(falls, key=lambda v: (-len(falls[v]), v)),
}
KS = (1, 3, 5, 10, 20, 40)
g = greedy(falls, 40, falls)
print("order\t" + "\t".join(f"{k} faults" for k in KS))
print("chosen for it", *(pct(g[k - 1][2], len(pred)) for k in KS), sep="\t")
for name, o in orders.items():
    print(name, *(after(o, k) for k in KS), sep="\t")
rng = random.Random(3)
mid = [[len(set().union(*(falls[v] for v in o[:k]))) for k in KS] for o in (rng.sample(sorted(falls), 40) for _ in range(100))]
print("at random, mean of 100", *(f"{sum(m[i] for m in mid) / 100 / len(pred):.0%}" for i in range(len(KS))), sep="\t")
print(f"all {len(falls)} workloads and Resources\t{after(sorted(falls), len(falls))} of {len(pred)}")

print("\n#\tbreak\ttype\tits APIs asked for\tlinks shown\tcounted in its blast radius today\trests on it\tnew\tso far\tlabels today\tlower domain")
for i, (v, new, done) in enumerate(g[:15], 1):
    apis = sorted({short(t) for _, t in shown[v] if t != v})
    labels = ", ".join(l["id"] for l in asked[v]["labels"]) or "-"
    print(i, short(v), node[v].get("type"), " ".join(apis) or "-", len(shown[v]), asked[v]["blastRadius"]["count"],
          len(falls[v]), new, pct(done, len(pred)), labels, short(domain[v]) if domain.get(v) else "-", sep="\t")
ten = [v for v, *_ in g[:10]]
for n in ("betweenness today", "what rests on it"):
    print(f"first 10 by {n}: " + " ".join(short(v) for v in orders[n][:10]))
print(f"links behind the first 10: {sum(len(shown[v]) for v in ten)} of {len(edges)}")

print("\ndoes the choice of 10 hold when the catalog is wrong? 12 draws, a share of the edges hidden; chosen on the full catalog")
def one(job):
    """One draw: the choice made again on what is left, and what the first choice is worth there."""
    d, seed = job
    rng = random.Random(seed)
    es = [e for e in edges if rng.random() >= d]
    h = hits(es)
    _, f = by_unit(es, h)
    again = greedy(f, 10, f)
    return (len(set(ten) & {v for v, *_ in again}), len(set().union(*(f.get(v, set()) for v in ten))) / total(h),
            again[-1][2] / total(h))


with multiprocessing.get_context("fork").Pool() as pool:
    for d in (0.05, 0.1, 0.3):
        k, fixed, best = (sum(c) / 12 for c in zip(*pool.map(one, [(d, n) for n in range(12)])))
        print(f"{d:.0%} hidden\tof the ten, still chosen {k:.1f}\tthey put to the test {fixed:.0%}\tthe best ten would {best:.0%}")
wide = sorted(maybe)
h = hits(wide)
_, f = by_unit(wide, h)
again = greedy(f, 10, f)
print(f"with the unknown edges too\tof the ten, still chosen {len(set(ten) & {v for v, *_ in again})}\tthey put to the test "
      f"{pct(len(set().union(*(f.get(v, set()) for v in ten))), total(h))}\tthe best ten would {pct(again[-1][2], total(h))}")

print("\n## 6. families of edges that carry: what a sample would say of the rest")
fam = collections.Counter()
for u, v in serving:
    fam[(node[u]["kind"], node[u].get("type"), node[v]["kind"], node[v].get("type"))] += 1
c = 0
print("source\ttarget\tedges\tshare so far")
for (a, b, x, y), n in sorted(fam.items(), key=lambda i: (-i[1], i[0]))[:12]:
    c += n
    print(f"{a} {b}\t{x} {y}\t{n}\t{pct(c, len(serving))}")
print(f"families {len(fam)}")
