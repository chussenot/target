"""Counts over the two hand-overs: exposure.tsv gives the role of what is removed, impact.tsv the rest."""
import collections
import csv
import sys

rows = lambda f: list(csv.DictReader(open(f), delimiter="\t"))
exposure, impact = rows(sys.argv[1]), rows(sys.argv[2])
role = {(r["scenario"], r["removed"]): r["role"] for r in exposure}
serves = lambda r: r["scenario"].startswith("D") or role[(r["scenario"], r["removed"])] in ("runtime", "unknown")
n = lambda r, *names: sum(int(r[x]) for x in names)

print("## by scenario and reading; A, B and C: what is removed serves, or may")
print("scenario\treading\tscenarios\texpose_something\tanother_domain\tanother_upper_domain\texposures\tno_system\tsystem_without_domain")
for code in ("A", "B", "C", "D-system", "D-owner", "D-type"):
    for reading in ("today", "with-unknown", "carries"):
        v = [r for r in impact if r["scenario"] == code and r["reading"] == reading and serves(r)]
        some = lambda name: sum(n(r, name) > 0 for r in v)
        print(code, reading, len(v), some("counted"), some("other_domains"), some("other_uppers"),
              *(sum(n(r, x) for r in v) for x in ("counted", "no_system", "system_without_domain")), sep="\t")
single = [r for r in impact if r["scenario"] in "ABC"]
v = [r for r in single if r["reading"] == "with-unknown" and serves(r)]
across = [r for r in v if n(r, "other_domains")]
print("## one entity that serves, unknown counted")
print("scenarios", len(v), "expose another domain", len(across), "of which the removed entity has no domain", sum(r["own_domain"] == "none" for r in across))
print("other domains: scenarios", dict(sorted(collections.Counter(n(r, "other_domains") for r in across).items())))
print("other upper domains: scenarios", dict(sorted(collections.Counter(n(r, "other_uppers") for r in across).items())))
print("something exposed has no domain", sum(n(r, "no_system", "system_without_domain") > 0 for r in v), "nothing exposed has one", sum(n(r, "counted") > 0 == n(r, "domains") for r in v))
print("## what TARGET counts today, every entity that something requires")
v = [r for r in single if r["reading"] == "today"]
print("targets", len(v), "the counts by domain leave dependents out", sum(n(r, "no_system", "system_without_domain") > 0 for r in v), "leave all of them out", sum(n(r, "counted") > 0 == n(r, "domains") for r in v))
split = collections.Counter()
for r in exposure:
    if r["reading"] == "today" and r["scenario"] in "ABC":
        split["removed does not serve"] += n(r, "exposed") if not serves(r) else 0
        split["removed serves, or may; exposed does not"] += n(r, "deployment", "other") if serves(r) else 0
        split["both serve, or may"] += n(r, "runtime", "unknown") if serves(r) else 0
print("exposures", sum(split.values()), dict(sorted(split.items())))
print("two readings that differ for something that serves:", sum(a != {**b, "reading": "carries"} for a, b in zip([r for r in single if r["reading"] == "carries" and serves(r)], [r for r in single if r["reading"] == "without-unknown" and serves(r)])), "(without the unknown, and carrying only)")
