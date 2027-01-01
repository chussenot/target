"""Disposable: three small measures.

    python3 -I more.py diff TARGET DATA    time and peak memory of `target diff` of a snapshot and itself changed
    python3 -I more.py edges DATA          the dependency edges of a snapshot by class and kind of their ends
    python3 -I more.py first TARGET DATA   the labels lost when the first incoming relation a dossier lists is withdrawn,
                                           for every "Potential SPOF", with the commands `dossier` and `whatif`
"""
import collections, concurrent.futures, json, os, pathlib, subprocess, sys, tempfile, time

def latest(data):
    return pathlib.Path(data, "snapshots", pathlib.Path(data, "latest").read_text().strip() + ".json")

def diff(tool, data):
    # Two snapshots are loaded whatever they hold, so one file is given twice, under two names.
    with tempfile.TemporaryDirectory() as tmp:
        ids = [str(latest(data))] * 2
        for run in range(3):
            start = time.monotonic()
            p = subprocess.Popen([tool, "diff", *ids, "--data-dir", data, "--format", "json"], stdout=open(os.path.join(tmp, "out"), "wb"))
            _, status, usage = os.wait4(p.pid, 0)
            assert status == 0
            print(f"diff data={os.path.basename(data)} run={run} wall_ms={(time.monotonic() - start) * 1e3:.1f} peak_rss_kb={usage.ru_maxrss}")

def edges(data):
    content = json.load(open(latest(data)))["content"]
    kind = {n["id"]: n["kind"] for n in content["nodes"]}
    rows = collections.Counter((e["class"], kind.get(e["source"]), kind.get(e["target"])) for e in content["edges"] if e["class"] not in ("ownership", "containment"))
    for key, n in sorted(rows.items(), key=str): print(*key, n)
    resource = sum(n for key, n in rows.items() if "resource" in key[1:])
    print(f"total={sum(rows.values())} with_a_resource={resource} without={sum(rows.values()) - resource}")

def first(tool, data):
    def ask(*args):
        out = json.loads(subprocess.run([tool, *args, "--data-dir", data, "--format", "json"], capture_output=True, check=True).stdout)
        return out.get("data", out)
    def one(ref):
        listed = ask("dossier", ref)["surfaces"]["edges"]["listed"]
        edges = next(e for e in listed if e["direction"] == "incoming")["edgeIds"]
        answer = ask("whatif", *(a for e in edges for a in ("--remove-edge", e.replace(" ", ","))))
        return any(t["ref"] == ref and "potential-spof" in t["lost"] for t in answer["labels"]["targets"])
    refs = [t["ref"] for t in ask("targets")["targets"] if any(l["id"] == "potential-spof" for l in t["labels"])]
    with concurrent.futures.ThreadPoolExecutor(4) as pool: lost = sum(pool.map(one, refs))
    print(f"potential_spof={len(refs)} label_lost_without_first_listed_incoming_relation={lost}")

{"diff": diff, "edges": edges, "first": first}[sys.argv[1]](*sys.argv[2:])
