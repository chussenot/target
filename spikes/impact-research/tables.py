"""The reading table of study 1, from the families of edges; and the two other tables of roles.

tables.py [--first] < families        the table. --first: as it was before the correction of the log
  --installation=carries|does-not-carry  one answer about every edge that touches an installation
tables.py roles guesses|none|three < roles    the operator's guesses taken, nothing from the operator, or
  the three types that weigh the most taken as serving, to see what an answer about them is worth
"""
import re
import sys

PLATFORM = "the team that owns the deployment tool"
OWNER = "the owner of the source"
OPERATOR = "the operator, by giving the role of the type"


def read(source_kind, source, edge, target, first):
    """One family of edges: the reading, the reason, who can confirm it. The first rule that applies."""
    if source == "verification":
        return "does-not-carry", "a test serves nobody: its own absence is no outage", "settled by the role"
    if "tracking" in (source, target):
        return "does-not-carry", "a record of work neither runs nor serves", "settled by the role"
    if "unknown" in (source, target):
        return "unknown", "the role of an end is not known", OPERATOR
    if "deployment" in (source, target):
        if source == "deployment":
            why = "it says what an installation requires, not what the installed thing uses while it runs"
        elif source_kind == "resource":
            why = "a resource requires what installs it, which is silent on what else uses the resource"
        else:
            why = "it requires what installs it: what it uses while it runs may be behind, or not"
        return "unknown", why, PLATFORM
    if "build" in (source, target):
        if first:
            return "unknown", "a library is not there at run time, and what it requires may be", OWNER
        return "carries", "a library is code inside its consumer: what it requires, the consumer requires (ADR 0010)", OWNER
    if edge == "api-provision":
        return "carries", "an interface is served by its provider", OWNER
    if edge == "api-consumption":
        return "carries", "the consumer requires the interface. That it waits for an answer is not said", OWNER
    return "carries", "one thing that serves requires another that serves", OWNER


def main():
    lines = [line.split("\t") for line in sys.stdin.read().splitlines()]
    if sys.argv[1:2] == ["roles"]:
        guess = sys.argv[2] == "guesses"
        print("\t".join(lines[0]))
        for kind, type_, role, entities, _, origin in lines[1:]:
            if guess and (found := re.search(r"guess \((\w+)\)", origin)):
                role = found[1]
            if sys.argv[2] == "three" and type_ in ("resource-type-8", "resource-type-11", "component-type-7"):
                role = "runtime"
            if sys.argv[2] == "none" and re.search(r"-type-\d+$", type_):
                role = "unknown"
            counted = {"runtime": "yes", "unknown": "maybe"}.get(role, "no")
            print(kind, type_, role, entities, counted, origin, sep="\t")
        return
    print("source_kind\tsource_role\tclass\ttarget_role\treading\tedges\treason\twho_can_confirm")
    for *family, edges in lines[1:]:
        reading, why, who = read(*family, "--first" in sys.argv)
        if who == PLATFORM and (answer := [a for a in sys.argv if a.startswith("--installation=")]):
            reading = answer[0].split("=")[1]
        print(*family, reading, edges, why, who, sep="\t")


main()
