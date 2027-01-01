"""Disposable: what `target proposal draft` answers for every labelled target of a data directory.

`python3 -I drafts.py TARGET DATA`, for docs/explanation/studies/choosing-an-experiment.md."""
import collections, concurrent.futures, json, subprocess, sys

tool, data = sys.argv[1:3]
run = lambda *a: json.loads(subprocess.run([tool, *a, "--data-dir", data, "--format", "json"], check=True, capture_output=True).stdout)
targets = {t["ref"]: t for t in run("targets")["data"]["targets"] if t["labels"]}
with concurrent.futures.ThreadPoolExecutor(4) as pool:
    drafts = dict(zip(targets, pool.map(lambda ref: run("proposal", "draft", ref)["data"], targets)))
if "--raw" in sys.argv:
    print(json.dumps(next(iter(drafts.values())), indent=1)); sys.exit()
count = collections.Counter
outcome = lambda d: d["outcome"] if d["outcome"] == "draft" else "refusal:" + d["reason"]
print(f"labelled targets={len(targets)}")
for key, n in sorted(count((targets[r]["kind"], outcome(d)) for r, d in drafts.items()).items()):
    print("by kind", *key, n)
made = {r: d["proposal"] for r, d in drafts.items() if d.get("proposal")}
observed = collections.defaultdict(list)
for ref, p in made.items():
    observed[p["validation"]["probes"][0]["observes"]].append(ref)
print(f"drafts={len(made)} distinct entities deleted from={len(observed)} entities named by several drafts={sum(len(v) > 1 for v in observed.values())}")
spof = [r for r in made if any(l["id"] == "potential-spof" for l in targets[r]["labels"])]
print(f"drafts of a potential-spof={len(spof)}")
several = [r for r in made if sum(l["id"] in ("potential-spof", "fan-in-hub", "transit-point") for l in targets[r]["labels"]) > 1]
print(f"targets that carry several of the three labels of a component draft={len(several)}")
# The dependents of a dossier, an API the target provides replaced by what requires it: what a
# second hypothesis would have to watch.
def watched(ref):
    questions = run("dossier", ref)["questions"]
    ids = next((q["ids"] for q in questions if q["template"] == "mitigation"), [])
    return [i for i in ids if i != ref]
with concurrent.futures.ThreadPoolExecutor(4) as pool:
    seen = dict(zip(spof, pool.map(watched, spof)))
components = sorted(sum(i.startswith("component:") for i in ids) for ids in seen.values())
print("declared dependents that are components, per draft of a potential-spof:", {q: components[min(len(components) - 1, len(components) * q // 100)] for q in (0, 25, 50, 75, 90, 100)})
print("none:", sum(f == 0 for f in components), "1:", sum(f == 1 for f in components), "2 to 5:", sum(2 <= f <= 5 for f in components), "6 to 20:", sum(6 <= f <= 20 for f in components), "more than 20:", sum(f > 20 for f in components))
