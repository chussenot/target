"""Disposable: writes `real-catalog` grown to a number of entities.

    uv run --no-project --with pyyaml python -I grow.py FIXTURE OUT ENTITIES [RELATIONS]

Copies of the fixture, the last one cut, numbered c00, c01, ... The hubs are shared: the top 1
percent of the nodes by number of dependents exists once, in the copy c00, and every copy depends
on that one. So the largest fan-in grows with the catalog, as a shared platform's does, and the
copies are joined. Systems, domains and groups are copied with their members.

With RELATIONS, `dependsOn` is added until the catalog declares that many relations: a random
Component or Resource that already declares a dependency gets one more, toward the target of a
random existing dependency, so the concentration is kept. Seeded.
"""
import random, sys, collections, math
import yaml

FORWARD = {"dependsOn", "consumesApi", "providesApi", "partOf", "ownedBy"}
fixture, out, size = sys.argv[1], sys.argv[2], int(sys.argv[3])
wanted = int(sys.argv[4]) if len(sys.argv) > 4 else 0
rng = random.Random(20270101)

entities = [d for d in yaml.load_all(open(f"{fixture}/entities.yaml"), Loader=yaml.CSafeLoader) if d]
ref = lambda e: f"{e['kind'].lower()}:default/{e['metadata']['name']}"
base = {}
for e in entities:
    spec = {"type": e["spec"]["type"]} if "type" in (e.get("spec") or {}) else {}
    pairs = [(r["type"], r["targetRef"]) for r in e.get("relations") or [] if r["type"] in FORWARD | {"apiProvidedBy"}]
    base[ref(e)] = (e["kind"], spec, pairs)
dependents = collections.Counter()
for kind, _, pairs in base.values():
    for t, to in pairs:
        if t in ("dependsOn", "consumesApi", "apiProvidedBy"):
            dependents[to] += 1
technical = [r for r, (k, _, _) in base.items() if k in ("Component", "API", "Resource")]
hubs = set(sorted(technical, key=lambda r: (-dependents[r], r))[: math.ceil(len(technical) / 100)])

grown = {}
copy = 0
while len(grown) < size:
    name = lambda r, c=copy: r.replace("/", "/c00-" if r in hubs else f"/c{c:02}-", 1)
    for r, (kind, spec, pairs) in base.items():
        if len(grown) == size:
            break
        if r in hubs and copy:
            continue
        grown[name(r)] = (kind, spec, {(t, name(to)) for t, to in pairs})
    copy += 1
declared = lambda: sum(1 for _, _, p in grown.values() for t, _ in p if t in FORWARD)
count = declared()
print(f"# {len(grown)} entities, {copy} copies, {len(hubs)} shared hubs, {count} declared relations", end="")
if wanted:
    existing = [(r, to) for r, (k, _, p) in grown.items() for t, to in p if t == "dependsOn"]
    sources = sorted({r for r, _ in existing})
    while count < wanted:
        r, to = rng.choice(sources), rng.choice(existing)[1]
        if r != to and ("dependsOn", to) not in grown[r][2]:
            grown[r][2].add(("dependsOn", to))
            count += 1
    print(f", {count} after the fill", end="")
print()
import os
os.makedirs(out, exist_ok=True)
with open(f"{out}/entities.yaml", "w") as f:
    for r, (kind, spec, pairs) in grown.items():
        f.write(f"---\napiVersion: backstage.io/v1alpha1\nkind: {kind}\nmetadata:\n  name: {r.split('/')[1]}\n  namespace: default\n")
        f.write(f"spec:\n  type: {spec['type']}\n" if "type" in spec else "spec: {}\n")
        if pairs:
            f.write("relations:\n" + "".join(f"- type: {t}\n  targetRef: {to}\n" for t, to in sorted(pairs)))
