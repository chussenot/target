#!/usr/bin/env python3
"""Test oracle for the `analysis` key of fixtures/backstage/<name>/expected.json.

A TEST ORACLE. Never shipped, never imported by the tool, and it shares no code with
`crates/`. It is deliberately naive: plain Python, no graph library, every shortest path
enumerated one by one, every articulation point and bridge found by removing the node or
the edge and counting what is left. It is slow on anything larger than a shape fixture,
and that is intended: it must be easy to read against spec `graph-analytics`, not fast.

It reads `entities.yaml` of each of the fourteen shape fixtures, recomputes every value of
`analysis` from the definitions of the spec (and the readings of fixtures/README.md), and
compares the result with the committed `expected.json`.

    python3 -I scripts/oracle.py                 check every shape fixture (exit 1 on a difference)
    python3 -I scripts/oracle.py --print star    print the `analysis` object of one fixture
    python3 -I scripts/oracle.py --write         rewrite `analysis` in every expected.json

`--write` keeps the `catalog` part of each file byte for byte. A difference it produces
is a change of the oracle of beads 2.2 to 2.8: review it by hand against the spec before
committing it. `mise run fixtures` runs the check.
"""

import json
import math
import sys
from fractions import Fraction
from pathlib import Path

FIXTURES = Path(__file__).resolve().parent.parent / "fixtures" / "backstage"

SHAPES = [
    "linear-chain",
    "star",
    "fan-out",
    "diamond",
    "shared-database",
    "bridge",
    "cycle",
    "disconnected",
    "multi-path",
    "library-pass-through",
    "self-consumption",
    "workload-hints",
    "workload-hints-changed",
    "proposal-rows",
]

# The defaults of spec `graph-analytics`, requirement "Label evidence and thresholds".
THRESHOLDS = {
    "excludedTypes": ["library"],
    "topPercent": 5,
    "fanInFloor": 5,
    "fanOutFloor": 5,
    "transitFloor": 5,
    "potentialSpofFloor": 5,
    "separatedFloor": 5,
}

D_KINDS = ("component", "api", "resource")
KIND_NAMES = {"component": "Component", "api": "API", "resource": "Resource"}


# --------------------------------------------------------------------------------------
# Reading entities.yaml: only the subset of YAML the shape fixtures use
# --------------------------------------------------------------------------------------


def unquoted(value):
    """A scalar without the quotes YAML needs around a name such as `y`."""
    value = value.strip()
    if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
        return value[1:-1]
    return value


def read_entities(path):
    """Each document as {ref, kind, type, relations: [(type, target)]}."""
    entities = []
    for document in path.read_text(encoding="utf-8").split("\n---\n"):
        kind = name = namespace = kind_type = None
        relations = []
        section = None
        pending = None
        for line in document.splitlines():
            if line.startswith("#") or not line.strip():
                continue
            if not line.startswith(" "):
                key, _, value = line.partition(":")
                section = key
                if key == "kind":
                    kind = value.strip()
                continue
            if line.startswith("  ") and not line.startswith("   "):
                key, _, value = line.strip().partition(":")
                value = unquoted(value)
                if section == "metadata" and key == "name":
                    name = value
                elif section == "metadata" and key == "namespace":
                    namespace = value
                elif section == "spec" and key == "type":
                    kind_type = value
                elif section == "relations" and key == "- type":
                    pending = value
            elif section == "relations" and line.startswith("    targetRef:"):
                relations.append((pending, unquoted(line.partition(":")[2])))
        if kind is None:
            continue
        entities.append(
            {
                "ref": f"{kind}:{namespace}/{name}".lower(),
                "kind": kind.lower(),
                "type": kind_type,
                "relations": relations,
            }
        )
    return entities


# --------------------------------------------------------------------------------------
# The catalog as a graph
# --------------------------------------------------------------------------------------


class Graph:
    """D of one fixture: nodes, masked nodes, class edges, and the attributes of each node."""

    def __init__(self, entities):
        by_ref = {entity["ref"]: entity for entity in entities}
        self.nodes = sorted(ref for ref, e in by_ref.items() if e["kind"] in D_KINDS)
        self.kind = {ref: by_ref[ref]["kind"] for ref in self.nodes}
        self.masked = sorted(
            ref
            for ref in self.nodes
            if self.kind[ref] == "component"
            and by_ref[ref]["type"] in THRESHOLDS["excludedTypes"]
        )
        self.unmasked = [ref for ref in self.nodes if ref not in self.masked]

        # Attributes. Ownership and containment are read here and nowhere else: they
        # never become an edge.
        def target_of(ref, relation, kind):
            found = [
                target
                for (name, target) in by_ref[ref]["relations"]
                if name == relation and target.startswith(kind + ":")
            ]
            return found[0] if found else None

        self.owner = {ref: target_of(ref, "ownedBy", "group") for ref in self.nodes}
        self.system = {ref: target_of(ref, "partOf", "system") for ref in self.nodes}
        self.domain = {}
        for ref in self.nodes:
            system = self.system[ref]
            self.domain[ref] = (
                target_of(system, "partOf", "domain") if system in by_ref else None
            )

        # Every declared dependency relation as (source, class, target), u requires v.
        # A pair gives the same triple from both sides. A target that is not a node of D
        # (the dangling one) gives nothing.
        raw = set()
        for entity in entities:
            here = entity["ref"]
            for relation, there in entity["relations"]:
                if relation == "dependsOn":
                    source, target, klass = here, there, None
                elif relation == "dependencyOf":
                    source, target, klass = there, here, None
                elif relation == "consumesApi":
                    source, target, klass = here, there, "api-consumption"
                elif relation == "apiConsumedBy":
                    source, target, klass = there, here, "api-consumption"
                elif relation == "providesApi":
                    # Reversed: the API requires its provider.
                    source, target, klass = there, here, "api-provision"
                elif relation == "apiProvidedBy":
                    source, target, klass = here, there, "api-provision"
                else:
                    continue
                if source not in self.kind or target not in self.kind:
                    continue
                if klass is None:
                    klass = (
                        "infrastructure"
                        if self.kind[target] == "resource"
                        else "technical"
                    )
                raw.add((source, klass, target))

        # Order of operations of the spec. (1) Provider sets, before any mask.
        self.providers = {}
        for source, klass, target in raw:
            if klass == "api-provision":
                self.providers.setdefault(source, set()).add(target)
        # (2) Every edge from a sole provider to its own API is left out.
        self.left_out = sorted(
            (s, k, t) for (s, k, t) in raw if self.providers.get(t) == {s}
        )
        kept = raw - set(self.left_out)
        # (3) Self-relations are dropped. (4) The mask removes no edge.
        self.edges = sorted((s, k, t) for (s, k, t) in kept if s != t)
        self.pairs = sorted({(s, t) for (s, _, t) in self.edges})
        self.succ = {ref: [] for ref in self.nodes}
        self.pred = {ref: [] for ref in self.nodes}
        for source, target in self.pairs:
            self.succ[source].append(target)
            self.pred[target].append(source)

    def multi_provider_apis(self):
        return {api for api, providers in self.providers.items() if len(providers) > 1}

    def reach(self, start, neighbours):
        """Every node reached from `start` by one edge or more, masked ones included."""
        seen = set()
        frontier = [start]
        while frontier:
            node = frontier.pop()
            for nxt in neighbours[node]:
                if nxt not in seen:
                    seen.add(nxt)
                    frontier.append(nxt)
        return seen

    def via_excluded(self, start, neighbours):
        """Unmasked nodes reached through masked nodes only, with at least one of them."""
        found = set()
        seen = set()
        frontier = [m for m in neighbours[start] if m in self.masked]
        while frontier:
            node = frontier.pop()
            if node in seen:
                continue
            seen.add(node)
            for nxt in neighbours[node]:
                if nxt in self.masked:
                    frontier.append(nxt)
                elif nxt != start:
                    found.add(nxt)
        direct = {m for m in neighbours[start] if m not in self.masked}
        return found - direct


def edge_id(edge):
    return " ".join(edge)


def frac(value):
    return {"num": value.numerator, "den": value.denominator}


def counted(ids):
    ids = sorted(ids)
    return {"count": len(ids), "ids": ids}


def rank_of(value, population):
    """1 plus the number of population members with a strictly greater value."""
    return 1 + sum(1 for other in population if other > value)


def top_rank(population_size):
    """The last rank inside the top p percent: max(1, ceil(p * population / 100))."""
    return max(1, math.ceil(Fraction(THRESHOLDS["topPercent"] * population_size, 100)))


# --------------------------------------------------------------------------------------
# The metrics, each by its definition
# --------------------------------------------------------------------------------------


def shortest_paths(graph, source, target):
    """Every shortest path from source to target, each as a list of nodes."""
    distance = {source: 0}
    layer = [source]
    while layer and target not in distance:
        following = []
        for node in layer:
            for nxt in graph.succ[node]:
                if nxt not in distance:
                    distance[nxt] = distance[node] + 1
                    following.append(nxt)
        layer = following
    if target not in distance:
        return []
    paths = []

    def extend(path):
        node = path[-1]
        if node == target:
            paths.append(list(path))
            return
        for nxt in graph.succ[node]:
            if distance.get(nxt) == distance[node] + 1 and distance[nxt] <= distance[target]:
                path.append(nxt)
                extend(path)
                path.pop()

    extend([source])
    return paths


def betweenness(graph):
    """Node and edge values before normalization, and the two path-count totals."""
    node_value = {ref: Fraction(0) for ref in graph.nodes}
    edge_value = {pair: Fraction(0) for pair in graph.pairs}
    for source in graph.unmasked:
        for target in graph.unmasked:
            if source == target:
                continue
            paths = shortest_paths(graph, source, target)
            for path in paths:
                share = Fraction(1, len(paths))
                for inner in path[1:-1]:
                    node_value[inner] += share
                for step in zip(path, path[1:]):
                    edge_value[step] += share
    return node_value, edge_value


def strongly_connected(graph):
    """The classes of mutual reachability, each sorted, in order of smallest member."""
    forward = {ref: graph.reach(ref, graph.succ) for ref in graph.nodes}
    classes = []
    placed = set()
    for ref in graph.nodes:
        if ref in placed:
            continue
        members = sorted(
            {ref} | {o for o in forward[ref] if ref in forward[o]}
        )
        placed.update(members)
        classes.append(members)
    return classes


def depths(graph, classes):
    """`above` and `below` of every node: longest chain in D with each class one step."""
    home = {ref: index for index, members in enumerate(classes) for ref in members}

    def longest(index, neighbours, memo):
        if index not in memo:
            best = 0
            for ref in classes[index]:
                for nxt in neighbours[ref]:
                    if home[nxt] != index:
                        best = max(best, 1 + longest(home[nxt], neighbours, memo))
            memo[index] = best
        return memo[index]

    below, above = {}, {}
    return {
        ref: {
            "above": longest(home[ref], graph.pred, above),
            "below": longest(home[ref], graph.succ, below),
        }
        for ref in graph.nodes
    }


def is_self_consumption(graph, members):
    """Exactly one Component, and otherwise only APIs that it provides."""
    components = [ref for ref in members if graph.kind[ref] == "component"]
    if len(components) != 1:
        return False
    return all(
        ref == components[0]
        or (graph.kind[ref] == "api" and components[0] in graph.providers.get(ref, ()))
        for ref in members
    )


def undirected(graph):
    return {
        ref: sorted(set(graph.succ[ref]) | set(graph.pred[ref])) for ref in graph.nodes
    }


def components(nodes, adjacency, without_node=None, without_edge=None):
    """Connected components of the undirected graph on `nodes`, after one removal."""
    left = [ref for ref in nodes if ref != without_node]
    found = []
    seen = set()
    for ref in left:
        if ref in seen:
            continue
        piece = set()
        frontier = [ref]
        while frontier:
            node = frontier.pop()
            if node in piece:
                continue
            piece.add(node)
            for nxt in adjacency[node]:
                if nxt == without_node or nxt not in nodes:
                    continue
                if without_edge in ((node, nxt), (nxt, node)):
                    continue
                frontier.append(nxt)
        seen |= piece
        found.append(sorted(piece))
    return found


def breakdown(graph, ids):
    """Counts by kind, system, domain and owner. A node lacking one is in no group."""

    def count(attribute):
        totals = {}
        for ref in ids:
            value = attribute[ref]
            if value is not None:
                totals[value] = totals.get(value, 0) + 1
        return dict(sorted(totals.items()))

    kinds = {ref: KIND_NAMES[graph.kind[ref]] for ref in ids}
    return {
        "byKind": count(kinds),
        "bySystem": count(graph.system),
        "byDomain": count(graph.domain),
        "byOwner": count(graph.owner),
    }


def spans(graph, ids):
    """The distinct systems, domains and owners among `ids`."""

    def distinct(attribute):
        return counted({attribute[ref] for ref in ids if attribute[ref] is not None})

    return {
        "systems": distinct(graph.system),
        "domains": distinct(graph.domain),
        "owners": distinct(graph.owner),
    }


# --------------------------------------------------------------------------------------
# The whole `analysis` object
# --------------------------------------------------------------------------------------


def analyse(entities):
    graph = Graph(entities)
    unmasked = graph.unmasked
    is_unmasked = set(unmasked).__contains__
    n = len(unmasked)
    multi = graph.multi_provider_apis()

    blast = {v: sorted(filter(is_unmasked, graph.reach(v, graph.pred) - {v})) for v in unmasked}
    exposure = {v: sorted(filter(is_unmasked, graph.reach(v, graph.succ) - {v})) for v in unmasked}
    fan_in = {v: sorted(filter(is_unmasked, graph.pred[v])) for v in unmasked}
    fan_out = {v: sorted(filter(is_unmasked, graph.succ[v])) for v in unmasked}
    fan_in_via = {v: graph.via_excluded(v, graph.pred) for v in unmasked}
    fan_out_via = {v: graph.via_excluded(v, graph.succ) for v in unmasked}
    node_value, edge_value = betweenness(graph)
    classes = strongly_connected(graph)
    depth = depths(graph, classes)

    # Cycles: classes of more than one node, self-consumption left out.
    large = [members for members in classes if len(members) > 1]
    cycles = [m for m in large if not is_self_consumption(graph, m)]
    not_reported = [m for m in large if is_self_consumption(graph, m)]
    cycle_of = {ref: members for members in cycles for ref in members}

    # U, its islands, and what one removal does to an island.
    adjacency = undirected(graph)
    islands = components(set(graph.nodes), adjacency)
    islands.sort(key=lambda members: (-len(members), members[0]))
    island_of = {ref: members for members in islands for ref in members}

    def split(pieces):
        sizes = sorted(len(piece) for piece in pieces)
        return {"pieces": sizes, "separated": sum(sizes) - max(sizes)}

    articulation = []
    for ref in graph.nodes:
        pieces = components(set(island_of[ref]), adjacency, without_node=ref)
        if len(pieces) > 1:
            entry = {"id": ref}
            entry.update(split(pieces))
            entry["masked"] = ref in graph.masked
            articulation.append(entry)
    bridges = []
    for a, b in sorted({tuple(sorted(pair)) for pair in graph.pairs}):
        pieces = components(set(island_of[a]), adjacency, without_edge=(a, b))
        if len(pieces) > 1:
            entry = {"nodes": [a, b]}
            entry.update(split(pieces))
            entry["edgeIds"] = [
                edge_id(e) for e in graph.edges if {e[0], e[2]} == {a, b}
            ]
            entry["masked"] = a in graph.masked or b in graph.masked
            bridges.append(entry)
    cut_node = {entry["id"]: entry for entry in articulation}
    cut_edge = {tuple(entry["nodes"]): entry for entry in bridges}

    # Ranks. Node populations are the unmasked nodes; the edge population is the pairs
    # with two unmasked endpoints.
    ranked_pairs = [p for p in graph.pairs if is_unmasked(p[0]) and is_unmasked(p[1])]
    node_top = top_rank(n)
    edge_top = top_rank(len(ranked_pairs))

    def node_rank(values, ref):
        return rank_of(values[ref], [values[other] for other in unmasked])

    fan_in_size = {v: len(fan_in[v]) for v in unmasked}
    fan_out_size = {v: len(fan_out[v]) for v in unmasked}

    nodes = {}
    for v in unmasked:
        kind = graph.kind[v]
        direct_spans = spans(graph, fan_in[v])
        transitive_spans = spans(graph, blast[v])
        through = sorted(multi & set(blast[v]))
        consumers = sorted(
            {
                s
                for (s, klass, t) in graph.edges
                if t == v and klass in ("api-consumption", "technical") and is_unmasked(s)
            }
        )
        ranks = {
            "fanIn": node_rank(fan_in_size, v),
            "fanOut": node_rank(fan_out_size, v),
            "betweenness": node_rank(node_value, v),
        }

        labels = []
        if ranks["fanIn"] <= node_top and fan_in_size[v] >= THRESHOLDS["fanInFloor"]:
            labels.append(
                {
                    "id": "fan-in-hub",
                    "value": fan_in_size[v],
                    "floor": THRESHOLDS["fanInFloor"],
                    "rank": ranks["fanIn"],
                    "population": n,
                    "ids": fan_in[v],
                }
            )
        if ranks["fanOut"] <= node_top and fan_out_size[v] >= THRESHOLDS["fanOutFloor"]:
            labels.append(
                {
                    "id": "fan-out-hub",
                    "value": fan_out_size[v],
                    "floor": THRESHOLDS["fanOutFloor"],
                    "rank": ranks["fanOut"],
                    "population": n,
                    "ids": fan_out[v],
                }
            )
        if (
            ranks["betweenness"] <= node_top
            and node_value[v] >= THRESHOLDS["transitFloor"]
            and len(fan_in[v]) + len(fan_in_via[v]) >= 1
            and len(fan_out[v]) + len(fan_out_via[v]) >= 1
        ):
            labels.append(
                {
                    "id": "transit-point",
                    "value": frac(node_value[v]),
                    "floor": THRESHOLDS["transitFloor"],
                    "rank": ranks["betweenness"],
                    "population": n,
                }
            )
        shared_over = consumers if kind == "api" else fan_in[v]
        shared_spans = spans(graph, shared_over)
        if kind in ("api", "resource") and (
            shared_spans["systems"]["count"] >= 2 or shared_spans["owners"]["count"] >= 2
        ):
            labels.append(
                {
                    "id": "shared-api" if kind == "api" else "shared-resource",
                    "systems": shared_spans["systems"]["ids"],
                    "owners": shared_spans["owners"]["ids"],
                    "ids": shared_over,
                }
            )
        if v in cut_node and cut_node[v]["separated"] >= THRESHOLDS["separatedFloor"]:
            labels.append(
                {
                    "id": "cluster-coupling",
                    "separated": cut_node[v]["separated"],
                    "pieces": cut_node[v]["pieces"],
                    "floor": THRESHOLDS["separatedFloor"],
                }
            )
        if v in cycle_of:
            labels.append({"id": "cycle-member", "ids": cycle_of[v]})
        if len(blast[v]) >= THRESHOLDS["potentialSpofFloor"] and (
            transitive_spans["systems"]["count"] >= 2
            or transitive_spans["owners"]["count"] >= 2
        ):
            labels.append(
                {
                    "id": "potential-spof",
                    "value": len(blast[v]),
                    "floor": THRESHOLDS["potentialSpofFloor"],
                    "systems": transitive_spans["systems"]["ids"],
                    "owners": transitive_spans["owners"]["ids"],
                    "throughMultiProviderApi": through,
                }
            )

        node = {
            "kind": KIND_NAMES[kind],
            "fanIn": {
                "direct": counted(fan_in[v]),
                "viaExcluded": counted(fan_in_via[v]),
                "rank": ranks["fanIn"],
            },
            "fanOut": {
                "direct": counted(fan_out[v]),
                "viaExcluded": counted(fan_out_via[v]),
                "rank": ranks["fanOut"],
            },
            "blastRadius": {
                **counted(blast[v]),
                "throughMultiProviderApi": through,
                **breakdown(graph, blast[v]),
            },
            "exposure": {**counted(exposure[v]), **breakdown(graph, exposure[v])},
            "depth": depth[v],
            "betweenness": {**frac(node_value[v]), "rank": ranks["betweenness"]},
            "sharing": {"direct": direct_spans, "transitive": transitive_spans},
        }
        if kind == "api":
            node["consumers"] = counted(consumers)
        node["labels"] = sorted(labels, key=lambda label: label["id"])
        nodes[v] = node

    d_simple = []
    for pair in graph.pairs:
        entry = {
            "source": pair[0],
            "target": pair[1],
            "edgeIds": [edge_id(e) for e in graph.edges if (e[0], e[2]) == pair],
            "betweenness": frac(edge_value[pair]),
        }
        labels = []
        if pair in ranked_pairs:
            rank = rank_of(edge_value[pair], [edge_value[p] for p in ranked_pairs])
            entry["betweenness"]["rank"] = rank
            bridge = cut_edge.get(tuple(sorted(pair)))
            if bridge and bridge["separated"] >= THRESHOLDS["separatedFloor"]:
                labels.append(
                    {
                        "id": "cluster-coupling",
                        "separated": bridge["separated"],
                        "pieces": bridge["pieces"],
                        "floor": THRESHOLDS["separatedFloor"],
                        "edgeIds": bridge["edgeIds"],
                    }
                )
            if rank <= edge_top and edge_value[pair] >= THRESHOLDS["transitFloor"]:
                labels.append(
                    {
                        "id": "transit-point",
                        "value": frac(edge_value[pair]),
                        "floor": THRESHOLDS["transitFloor"],
                        "rank": rank,
                        "population": len(ranked_pairs),
                    }
                )
        entry["labels"] = labels
        d_simple.append(entry)

    return {
        "thresholds": THRESHOLDS,
        "n": n,
        "masked": graph.masked,
        "rankPopulations": {
            "nodes": {"size": n, "topRank": node_top},
            "edges": {"size": len(ranked_pairs), "topRank": edge_top},
        },
        "d": {
            "edges": [edge_id(e) for e in graph.edges],
            "leftOut": [edge_id(e) for e in graph.left_out],
        },
        "dSimple": d_simple,
        "nodes": nodes,
        "cycles": [
            {"members": m, "throughMultiProviderApi": bool(multi & set(m))} for m in cycles
        ],
        "notReportedAsCycle": not_reported,
        "islands": [{"size": len(m), "members": m} for m in islands],
        "articulationPoints": articulation,
        "bridges": bridges,
    }


# --------------------------------------------------------------------------------------
# Writing and comparing
# --------------------------------------------------------------------------------------

WIDTH = 110


def render(value, indent):
    """JSON with two-space indentation, a value that fits on the line kept on one line."""
    flat = json.dumps(value, ensure_ascii=False)
    if len(flat) + indent <= WIDTH or not isinstance(value, (dict, list)) or not value:
        return flat
    pad = " " * (indent + 2)
    if isinstance(value, dict):
        items = [f"{pad}{json.dumps(k)}: {render(v, indent + 2)}" for k, v in value.items()]
        return "{\n" + ",\n".join(items) + "\n" + " " * indent + "}"
    items = [pad + render(item, indent + 2) for item in value]
    return "[\n" + ",\n".join(items) + "\n" + " " * indent + "]"


def with_analysis(text, analysis):
    """The text of an expected.json with its `analysis` replaced, `catalog` untouched."""
    marker = ',\n  "analysis": '
    head = text.split(marker)[0] if marker in text else text.rstrip()[:-1].rstrip()
    return head + marker + render(analysis, 2) + "\n}\n"


def differences(found, wanted, path="analysis"):
    if type(found) is not type(wanted):
        return [f"{path}: file has {json.dumps(found)}, oracle computes {json.dumps(wanted)}"]
    if isinstance(found, dict):
        out = []
        for key in sorted(set(found) | set(wanted)):
            if key not in found:
                out.append(f"{path}.{key}: missing from the file")
            elif key not in wanted:
                out.append(f"{path}.{key}: not computed by the oracle")
            else:
                out += differences(found[key], wanted[key], f"{path}.{key}")
        return out
    if isinstance(found, list) and len(found) == len(wanted):
        out = []
        for index, (a, b) in enumerate(zip(found, wanted)):
            out += differences(a, b, f"{path}[{index}]")
        return out
    if found != wanted:
        return [f"{path}: file has {json.dumps(found)}, oracle computes {json.dumps(wanted)}"]
    return []


def main(arguments):
    mode = arguments[0] if arguments else "--check"
    if mode == "--print" and len(arguments) == 2 and arguments[1] in SHAPES:
        entities = read_entities(FIXTURES / arguments[1] / "entities.yaml")
        print(render(analyse(entities), 0))
        return 0
    if mode not in ("--check", "--write") or len(arguments) > 1:
        print(__doc__, file=sys.stderr)
        return 2
    failed = False
    for name in SHAPES:
        directory = FIXTURES / name
        analysis = analyse(read_entities(directory / "entities.yaml"))
        expected = directory / "expected.json"
        text = expected.read_text(encoding="utf-8")
        if mode == "--write":
            expected.write_text(with_analysis(text, analysis), encoding="utf-8")
            print(f"{name}: written")
            continue
        found = json.loads(text).get("analysis")
        if found is None:
            print(f"{name}: expected.json has no `analysis`")
            failed = True
            continue
        # Through JSON, so that both sides hold the same types.
        problems = differences(found, json.loads(json.dumps(analysis)))
        for problem in problems:
            print(f"{name}: {problem}")
        failed = failed or bool(problems)
        if not problems:
            print(f"{name}: analysis agrees with the oracle")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
