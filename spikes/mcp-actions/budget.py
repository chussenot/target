#!/usr/bin/env python3
"""Size of each answer an agent would get, before and after the reduction rule of ADR 0033.

Usage: budget.py BASE_URL TOKEN, against `target serve` on a snapshot of real-catalog.
"""
import json
import sys
import urllib.parse
import urllib.request

BASE, TOKEN = sys.argv[1:]
BUDGET = 30_000


def get(route, **query):
    url = f"{BASE}/api/v1/{route}?{urllib.parse.urlencode(query, doseq=True)}"
    request = urllib.request.Request(url, headers={"Authorization": f"Bearer {TOKEN}"})
    return json.load(urllib.request.urlopen(request))


def size(value):
    return len(json.dumps(value, separators=(",", ":"), ensure_ascii=False))


def cut(value, limit, path, log):
    """Cut every list of `value`, all of them whole as the service gave them, and log the totals."""
    if isinstance(value, dict):
        return {k: cut(v, limit, f"{path}.{k}", log) for k, v in value.items()}
    if isinstance(value, list):
        if len(value) > limit:
            log.append({"path": path, "returned": limit, "total": len(value)})
        return [cut(v, limit, f"{path}[{i}]", log) for i, v in enumerate(value[:limit])]
    return value


def halve(answer, limit):
    """The first answer under the budget, from `limit` down; None when even 1 is over."""
    while True:
        document = answer(limit)
        if size(document) <= BUDGET:
            return size(document), limit
        if limit == 1:
            return None
        limit //= 2


def whole(document):
    """For a route that returns its lists whole."""
    def answer(limit):
        log = []
        return {"data": cut(document["data"], limit, "data", log), "cut": log,
                **{k: v for k, v in document.items() if k != "data"}}
    return answer


def dossier(ref):
    """The service cuts the lists that stand beside a count; two lists of `surfaces` come whole."""
    def answer(limit):
        document, log = get("dossier", ref=ref, listLimit=limit), []
        for section in ("questions", "unknowns"):
            for item in document[section]:
                item.pop("parts", None), item.pop("ids", None)
        for name in ("apis", "resources"):
            surfaces = document["surfaces"]
            surfaces[name] = cut(surfaces[name], limit, f"surfaces.{name}", log)
        document["cut"] = log
        return document
    return answer


def targets(**query):
    """Rows are never cut: a page over the budget is asked again with fewer rows."""
    def answer(limit):
        document = get("targets", limit=limit, **query)
        data = document["data"]
        del data["facets"], data["groups"]
        for row in data["targets"]:
            row["labels"] = [{"id": x["id"], "displayText": x["displayText"]} for x in row["labels"]]
        return document
    return answer


def report(name, raw, answers):
    withheld = answers.count(None)
    kept = [a for a in answers if a]
    print(f"{name:17} served {raw:7,}  worst {max(kept)[0]:6,}  lowest limit {min(a[1] for a in kept)}"
          f"  over budget {withheld} of {len(answers)}")


SORTS = ("-fan-in", "-fan-out", "-blast-radius", "-exposure", "-betweenness")
hubs = sorted({row["ref"] for s in SORTS for row in get("targets", sort=s, limit=40)["data"]["targets"]})
print(f"{len(hubs)} hubs; budget {BUDGET:,}")
for ref in hubs[:20]:  # the two lists the plugin cuts are whole whatever the limit
    a, b = (get("dossier", ref=ref, listLimit=n)["surfaces"] for n in (1, 500))
    assert all(len(a[k]) == len(b[k]) for k in ("apis", "resources")), ref
document = get("coverage")
report("get-coverage", size(document), [halve(whole(document), 10)])
for n in (10, 25):
    report(f"list-targets {n}", max(size(get("targets", sort=s, limit=n)) for s in SORTS),
           [halve(targets(sort=s), n) for s in SORTS])
report("get-dossier", max(size(get("dossier", ref=h)) for h in hubs), [halve(dossier(h), 10) for h in hubs])
removals = [get("whatif", remove=h) for h in hubs]
report("simulate-removal", max(map(size, removals)), [halve(whole(d), 10) for d in removals])
around = [get("graph/neighborhood", ref=h, depth=3, direction="both")["data"] for h in hubs]
per = max(size(d) / (len(d["nodes"]) + len(d["edges"])) for d in around)
print(f"get-neighbourhood served {max(map(size, around)):7,}  {per:.0f} characters an element")
print(f"get-proposal      draft or refusal {max(size(get('proposal', ref=h)) for h in hubs):,}")
print(f"get-snapshot {size(get('snapshots')):,}; list-proposals, one stored {size(get('proposals')):,}")
