#!/usr/bin/env python3
"""Turn a dump of a real catalog into an anonymous fixture.

Never shipped, never imported by the tool. It reads a directory holding one YAML file per
catalog entity, as the catalog API returns them, and writes `entities.yaml` and
`expected.json` in the format of fixtures/README.md. Needs PyYAML:

    uv run --no-project --with pyyaml python -I fixtures/tools/anonymise.py DUMP_DIR fixtures/real-catalog

What it keeps is the shape: kinds, `spec.type`, `spec.lifecycle`, the declarations of
KEPT_REFS and every relation. What it replaces or drops:

- every name becomes `<type>-<number>` (`<kind>-<number>` without a type), numbered in the
  order of a hash of the original ref, so that the numbers say nothing of the names;
- every namespace becomes `default`, and every apiVersion `backstage.io/v1alpha1`: the
  fixture check asks for both;
- annotations, titles, descriptions, links, tags, user profiles and every other field are
  dropped; an API definition becomes STUB when its type is `openapi`, and is dropped otherwise.

The target of a relation that is not an entity of the dump stays dangling, as `missing-<number>`.
"""

import hashlib
import json
import re
import sys
from collections import Counter
from pathlib import Path

import yaml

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
    "parent": "group",
    "children": "group",
    "memberOf": "group",
    "members": "user",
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


def full_ref(written, kind, namespace):
    """A ref as written, made `kind:namespace/name` in lower case, as the catalog does."""
    if ":" in written:
        kind, written = written.split(":", 1)
    if "/" in written:
        namespace, written = written.split("/", 1)
    return f"{kind}:{namespace}/{written}".lower()


def main(dump, out):
    entities = [yaml.load(path.read_text(), Loader=yaml.CSafeLoader) for path in sorted(dump.rglob("*.yaml"))]

    def own_ref(entity):
        return full_ref(entity["metadata"]["name"], entity["kind"], entity["metadata"].get("namespace", "default"))

    # The pseudonym of every ref: an entity's from its type, a dangling target's `missing`.
    label = {}
    for entity in entities:
        kind = (entity.get("spec") or {}).get("type") or entity["kind"]
        label[own_ref(entity)] = re.sub(r"[^a-z0-9]+", "-", str(kind).lower()).strip("-")
    assert len(label) == len(entities), "two entities share a ref"
    targets = {relation["targetRef"].lower() for entity in entities for relation in entity.get("relations") or []}
    for target in targets - label.keys():
        label[target] = "missing"
    renamed, counters = {}, Counter()
    for ref in sorted(label, key=lambda ref: hashlib.sha256(ref.encode()).hexdigest()):
        kind = ref.split(":", 1)[0]
        counters[kind, label[ref]] += 1
        renamed[ref] = f"{kind}:default/{label[ref]}-{counters[kind, label[ref]]:04d}"

    documents, triples = [], []
    for entity in entities:
        ref = renamed[own_ref(entity)]
        name = ref.split("/", 1)[1]
        namespace = entity["metadata"].get("namespace", "default")
        source = entity.get("spec") or {}
        spec = {key: str(source[key]) for key in ("type", "lifecycle") if source.get(key)}
        for field, kind in KEPT_REFS.items():
            value = source.get(field)
            many = isinstance(value, list)
            refs = [renamed.get(full_ref(item, kind, namespace)) for item in (value if many else [value]) if isinstance(item, str)]
            # A declaration whose target the catalog made no relation of has no pseudonym: dropped.
            refs = sorted({item for item in refs if item})
            if many:
                spec[field] = refs
            elif refs:
                spec[field] = refs[0]
        if entity["kind"] == "API" and source.get("type") == "openapi" and source.get("definition"):
            spec["definition"] = STUB.format(name=name)
        relations = sorted({(relation["type"], renamed[relation["targetRef"].lower()]) for relation in entity.get("relations") or []})
        triples += [(ref, kind, target) for kind, target in relations]
        documents.append(
            (
                ref,
                {
                    "apiVersion": "backstage.io/v1alpha1",
                    "kind": entity["kind"],
                    "metadata": {"name": name, "namespace": "default"},
                    "spec": spec,
                    "relations": [{"type": kind, "targetRef": target} for kind, target in relations],
                },
            )
        )
    documents.sort()
    triples.sort()
    refs = [ref for ref, _ in documents]

    # Self-check: nothing but pseudonyms is left where a name can be.
    pseudonym = re.compile(r"^[a-z]+:default/[a-z0-9-]+-\d{4,}$")
    assert all(pseudonym.match(ref) for ref in renamed.values())
    for _, document in documents:
        for field, value in document["spec"].items():
            if field in KEPT_REFS:
                assert all(pseudonym.match(item) for item in ([value] if isinstance(value, str) else value))

    out.mkdir(parents=True, exist_ok=True)
    header = (
        f"# Fixture `{out.name}`: a real catalog, anonymised by fixtures/tools/anonymise.py. Not written by hand.\n"
        "# Format and rules: fixtures/README.md. Checked by `mise run fixtures`.\n"
    )
    body = "".join("---\n" + yaml.dump(document, Dumper=yaml.CSafeDumper, sort_keys=False) for _, document in documents)
    (out / "entities.yaml").write_text(header + body)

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


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(Path(sys.argv[1]), Path(sys.argv[2]))
