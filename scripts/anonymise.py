#!/usr/bin/env python3
"""Turn a dump of a real catalog into an anonymous fixture that holds what `target` ingests.

Never shipped, never imported by the tool. It writes `entities.yaml` and `expected.json` in
the format of fixtures/README.md. Needs PyYAML:

    uv run --no-project --with pyyaml python -I scripts/anonymise.py DUMP_DIR fixtures/backstage/real-catalog
    uv run --no-project --with pyyaml python -I scripts/anonymise.py --reduce fixtures/backstage/real-catalog

The first form reads a directory holding one YAML file per catalog entity, as the catalog API
returns them. The second applies the same rules to a fixture that exists, in place: once, for
a second run numbers the names and the types again.

What is kept is what `target ingest` makes a snapshot of, and no more:

- the entities it makes a node of: KEPT_KINDS, and the Users a kept entity is owned by;
- between them, the relations of KEPT_RELATIONS; a relation toward a removed entity goes with
  it, and one toward no entity at all stays dangling, as `missing-<number>`;
- of `spec`: `lifecycle`, `type`, the declarations of KEPT_REFS, and STUB for the definition of
  an API of type `openapi`.

What is replaced:

- every name, by `<kind>-<number>`, numbered per kind in the order of a hash of the ref it
  had, so that the numbers say nothing of the names;
- every type that is not in KEPT_TYPES, by `<kind>-type-<n>`, where n is the rank of the value
  by number of entities within its kind: entities of one type keep one token;
- every namespace, by `default`, and every apiVersion, by `backstage.io/v1alpha1`.

Everything else is dropped. `--map PATH` writes the old ref of every new ref, as JSON, to a
path outside this repository: it gives the old names back, and is never committed.
"""

import argparse
import hashlib
import json
import re
import sys
from collections import Counter
from pathlib import Path

import yaml

# The kinds `target ingest` makes nodes of. A User is one only when it owns a kept entity.
KEPT_KINDS = {"component", "api", "resource", "system", "domain", "group"}

# The relation pairs `target` stores as edges or reads as attributes.
KEPT_RELATIONS = {
    "dependsOn",
    "dependencyOf",
    "consumesApi",
    "apiConsumedBy",
    "providesApi",
    "apiProvidedBy",
    "partOf",
    "hasPart",
    "ownedBy",
    "ownerOf",
}

# spec field -> the kind of a ref written without one.
KEPT_REFS = {
    "owner": "group",
    "system": "system",
    "domain": "domain",
    "subdomainOf": "domain",
    "dependsOn": "component",
    "dependencyOf": "component",
    "subcomponentOf": "component",
    "providesApis": "api",
    "consumesApis": "api",
}

# The types kept as they are: the well-known values of Backstage's descriptor format that
# `target` reads (`library` is excluded by default; the type of an API says how its
# definition is read), and no word of the organisation's own.
KEPT_TYPES = {
    "component": {"service", "website", "library"},
    "api": {"openapi", "asyncapi", "graphql", "grpc"},
    "resource": {"database"},
    "group": {"team"},
}

STUB = """openapi: 3.0.3
info:
  title: {name}
  version: 1.0.0
paths:
  /items:
    get:
      responses:
        "200":
          description: OK
"""

REPOSITORY = Path(__file__).resolve().parent.parent


def digest(text):
    return hashlib.sha256(text.encode()).hexdigest()


def full_ref(written, kind, namespace):
    """A ref as written, made `kind:namespace/name` in lower case, as the catalog does."""
    if ":" in written:
        kind, written = written.split(":", 1)
    if "/" in written:
        namespace, written = written.split("/", 1)
    return f"{kind}:{namespace}/{written}".lower()


def own_ref(entity):
    return full_ref(entity["metadata"]["name"], entity["kind"], entity["metadata"].get("namespace", "default"))


def relations_of(entity):
    return [(relation["type"], relation["targetRef"].lower()) for relation in entity.get("relations") or []]


def kept_entities(entities):
    """The entities `target ingest` makes a node of."""
    kind = {own_ref(entity): entity["kind"].lower() for entity in entities}
    assert len(kind) == len(entities), "two entities share a ref"
    kept = {ref for ref in kind if kind[ref] in KEPT_KINDS}
    owners = set()
    for entity in entities:
        ref = own_ref(entity)
        for relation, target in relations_of(entity):
            if relation == "ownedBy" and ref in kept:
                owners.add(target)
            if relation == "ownerOf" and target in kept:
                owners.add(ref)
    kept |= {ref for ref in owners if kind.get(ref) == "user"}
    return [entity for entity in entities if own_ref(entity) in kept], set(kind) - kept


def type_tokens(entities):
    """(kind, type) -> the type the fixture holds: the value itself, or its token."""
    counts = Counter()
    for entity in entities:
        value = (entity.get("spec") or {}).get("type")
        if value:
            counts[entity["kind"].lower(), str(value)] += 1
    tokens, rank = {}, Counter()
    for (kind, value), _ in sorted(counts.items(), key=lambda item: (item[0][0], -item[1], digest(item[0][1]))):
        if value in KEPT_TYPES.get(kind, ()):
            tokens[kind, value] = value
        else:
            rank[kind] += 1
            tokens[kind, value] = f"{kind}-type-{rank[kind]}"
    return tokens


def reduce(entities):
    """The documents of the fixture, sorted by ref, and the old ref of every new one."""
    entities, removed = kept_entities(entities)
    tokens = type_tokens(entities)

    # What each kept entity still points to: a kept relation toward anything but a removed entity.
    relations = {
        own_ref(entity): sorted(
            {(kind, target) for kind, target in relations_of(entity) if kind in KEPT_RELATIONS and target not in removed}
        )
        for entity in entities
    }
    label = {ref: ref.split(":", 1)[0] for ref in relations}
    for targets in relations.values():
        for _, target in targets:
            label.setdefault(target, "missing")
    renamed, counters = {}, Counter()
    for ref in sorted(label, key=digest):
        kind = ref.split(":", 1)[0]
        counters[kind, label[ref]] += 1
        renamed[ref] = f"{kind}:default/{label[ref]}-{counters[kind, label[ref]]:04d}"

    documents = []
    for entity in entities:
        old = own_ref(entity)
        ref = renamed[old]
        name = ref.split("/", 1)[1]
        kind = entity["kind"].lower()
        namespace = entity["metadata"].get("namespace", "default")
        source = entity.get("spec") or {}
        spec = {}
        if source.get("type"):
            spec["type"] = tokens[kind, str(source["type"])]
        if source.get("lifecycle"):
            spec["lifecycle"] = str(source["lifecycle"])
        for field, default_kind in KEPT_REFS.items():
            value = source.get(field)
            many = isinstance(value, list)
            refs = [
                renamed.get(full_ref(item, default_kind, namespace))
                for item in (value if many else [value])
                if isinstance(item, str)
            ]
            # A declaration toward a removed entity, or one the catalog made no relation of, has
            # no pseudonym: dropped.
            refs = sorted({item for item in refs if item})
            if many:
                spec[field] = refs
            elif refs:
                spec[field] = refs[0]
        if kind == "api" and source.get("type") == "openapi" and source.get("definition"):
            spec["definition"] = STUB.format(name=name)
        documents.append(
            (
                ref,
                {
                    "apiVersion": "backstage.io/v1alpha1",
                    "kind": entity["kind"],
                    "metadata": {"name": name, "namespace": "default"},
                    "spec": spec,
                    "relations": [
                        {"type": kind, "targetRef": target}
                        for kind, target in sorted((kind, renamed[target]) for kind, target in relations[old])
                    ],
                },
            )
        )
    documents.sort(key=lambda document: document[0])
    check(documents)
    return documents, {new: old for old, new in renamed.items()}


def check(documents):
    """Self-check: the fixture holds nothing but what the rules above keep."""
    pseudonym = re.compile(r"^([a-z]+):default/(\1|missing)-\d{4,}$")
    token = re.compile(r"^([a-z]+)-type-\d+$")
    refs = {ref for ref, _ in documents}
    owned = {relation["targetRef"] for _, document in documents for relation in document["relations"] if relation["type"] == "ownedBy"}
    for ref, document in documents:
        kind = document["kind"].lower()
        assert pseudonym.match(ref), ref
        assert ref.split("/", 1)[1].startswith(kind + "-"), ref
        assert kind in KEPT_KINDS or (kind == "user" and ref in owned), f"{ref}: not a node of an ingest"
        for relation in document["relations"]:
            assert relation["type"] in KEPT_RELATIONS, f"{ref}: {relation['type']}"
            target = relation["targetRef"]
            assert pseudonym.match(target), target
            assert target in refs or "/missing-" in target, f"{ref}: {target} is neither an entity nor dangling"
        for field, value in document["spec"].items():
            if field == "type":
                match = token.match(value)
                assert value in KEPT_TYPES.get(kind, ()) or (match and match.group(1) == kind), f"{ref}: type {value}"
            elif field in KEPT_REFS:
                assert all(pseudonym.match(item) for item in ([value] if isinstance(value, str) else value)), ref
            else:
                assert field == "lifecycle" or (field == "definition" and value == STUB.format(name=document["metadata"]["name"])), (
                    f"{ref}: spec.{field}"
                )
        assert set(document) == {"apiVersion", "kind", "metadata", "spec", "relations"}, ref
        assert set(document["metadata"]) == {"name", "namespace"}, ref


def write(documents, out):
    out.mkdir(parents=True, exist_ok=True)
    header = (
        f"# Fixture `{out.name}`: a real catalog, anonymised by scripts/anonymise.py. Not written by hand.\n"
        "# Format and rules: fixtures/README.md. Checked by `mise run fixtures`.\n"
    )
    body = "".join("---\n" + yaml.dump(document, Dumper=yaml.CSafeDumper, sort_keys=False) for _, document in documents)
    (out / "entities.yaml").write_text(header + body)

    refs = [ref for ref, _ in documents]
    triples = sorted((ref, relation["type"], relation["targetRef"]) for ref, document in documents for relation in document["relations"])
    line = lambda triple: json.dumps(dict(zip(("source", "type", "target"), triple)))
    expected = (
        "{\n"
        f'  "fixture": {json.dumps(out.name)},\n'
        '  "catalog": {\n'
        f'    "entityCount": {len(refs)},\n'
        f'    "entityCountByKind": {json.dumps(dict(sorted(Counter(d["kind"] for _, d in documents).items())))},\n'
        '    "entityRefs": [\n' + ",\n".join(f"      {json.dumps(ref)}" for ref in refs) + "\n    ],\n"
        f'    "relationCount": {len(triples)},\n'
        '    "relations": [\n' + ",\n".join(f"      {line(triple)}" for triple in triples) + "\n    ],\n"
        f'    "danglingTargets": {json.dumps(sorted({t for _, _, t in triples} - set(refs)))}\n'
        "  }\n}\n"
    )
    (out / "expected.json").write_text(expected)
    print(f"{out.name}: {len(refs)} entities, {len(triples)} relations")


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("source", type=Path, help="a dump directory, or with --reduce a fixture directory")
    parser.add_argument("out", type=Path, nargs="?", help="the fixture directory to write; not with --reduce")
    parser.add_argument("--reduce", action="store_true", help="apply the rules to the fixture SOURCE, in place")
    parser.add_argument("--map", type=Path, help="write the old ref of every new ref here, outside the repository")
    arguments = parser.parse_args()
    if arguments.reduce == bool(arguments.out):
        parser.error("give DUMP_DIR and OUT_DIR, or --reduce FIXTURE_DIR")
    if arguments.map and arguments.map.resolve().is_relative_to(REPOSITORY):
        parser.error("--map gives the old names back: its path must be outside this repository")

    load = lambda text: yaml.load_all(text, Loader=yaml.CSafeLoader)
    if arguments.reduce:
        entities = [entity for entity in load((arguments.source / "entities.yaml").read_text()) if entity]
    else:
        entities = [entity for path in sorted(arguments.source.rglob("*.yaml")) for entity in load(path.read_text()) if entity]
    documents, origin = reduce(entities)
    write(documents, arguments.source if arguments.reduce else arguments.out)
    if arguments.map:
        arguments.map.write_text(json.dumps(origin, indent=0, sort_keys=True))


if __name__ == "__main__":
    sys.exit(main())
