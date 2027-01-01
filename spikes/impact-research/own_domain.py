"""The 174 Resources that declare a domain of their own: does it ever say more than their system?"""
import collections
import pathlib
import sys

import yaml

loader = getattr(yaml, "CSafeLoader", yaml.SafeLoader)
entities = [e for f in sorted(pathlib.Path(sys.argv[1]).glob("*.yaml")) for e in yaml.load_all(f.read_text(), Loader=loader) if e]
last = lambda ref: ref.split("/")[-1].split(":")[-1]
systems = {e["metadata"]["name"]: e["spec"].get("domain") for e in entities if e["kind"] == "System"}
domains = {e["metadata"]["name"]: e["spec"].get("type") for e in entities if e["kind"] == "Domain"}
count = collections.Counter()
for e in entities:
    if e["kind"] == "Resource" and e["spec"].get("domain"):
        own, system = last(e["spec"]["domain"]), e["spec"].get("system")
        through = systems.get(last(system)) if system else None
        said = "its system declares none" if not through else "the same as its system" if last(through) == own else "another than its system"
        placed = f", system {last(system)}" if said.endswith("none") and system else ""
        count[(said + placed, domains.get(own, "a domain the catalog does not hold"))] += 1
        linked = any(r["type"] == "partOf" and r["targetRef"].startswith("domain:") for r in e.get("relations", []))
        count[("a partOf relation to a domain", str(linked))] += 1
for (said, what), n in sorted(count.items()):
    print(f"{said}\t{what}\t{n}")
