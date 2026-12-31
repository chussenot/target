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
    if isinstance(value, dict):
        return {k: cut(v, limit, f"{path}.{k}" if path else k, log) for k, v in value.items()}
    if isinstance(value, list):
        if len(value) > limit:
            log.append({"path": path, "returned": limit, "total": len(value)})
        return [cut(v, limit, f"{path}[{i}]", log) for i, v in enumerate(value[:limit])]
    return value


def fit(document, limit):
    while True:
        log = []
        answer = cut(document, limit, "", log)
        answer["cut"] = log
        if size(answer) <= BUDGET or limit == 1:
            return size(answer), limit
        limit //= 2


def targets(document):
    data = document["data"]
    del data["facets"], data["groups"]
    for row in data["targets"]:
        row["labels"] = [{"id": x["id"], "displayText": x["displayText"]} for x in row["labels"]]
    return document


def dossier(document):
    for section in ("questions", "unknowns"):
        for item in document[section]:
            item.pop("parts", None), item.pop("ids", None)
    return document


hubs = sorted({row["ref"] for sort in ("-fan-in", "-fan-out", "-blast-radius", "-exposure", "-betweenness")
               for row in get("targets", sort=sort, limit=6)["data"]["targets"]})
print(f"{len(hubs)} hubs; budget {BUDGET}")
print("get-coverage      raw", size(get("coverage")), "-> size, listLimit", fit(get("coverage"), 10))
for n in (10, 20, 25):
    pages = [get("targets", sort=s, limit=n) for s in ("-blast-radius", "-fan-in", "-fan-out")]
    print(f"list-targets {n:3}  raw", max(map(size, pages)), "->", max(size(targets(p)) for p in pages))
for name, route, reduce, key in (("get-dossier", "dossier", dossier, "ref"),
                                 ("simulate-removal", "whatif", lambda d: d, "remove")):
    raw = [get(route, **{key: h}) for h in hubs]
    print(f"{name:17} raw", max(map(size, raw)), "-> worst", max(fit(reduce(d), 10) for d in raw),
          "lowest listLimit", min(fit(reduce(d), 10)[1] for d in raw))
raw = [get("graph/neighborhood", ref=h, depth=3, direction="both")["data"] for h in hubs]
per = max(size(d) / (len(d["nodes"]) + len(d["edges"])) for d in raw)
print("get-neighbourhood raw", max(map(size, raw)), f"-> no cut without the service; {per:.0f} characters an element")
print("get-proposal      raw", max(size(get("proposal", ref=h)) for h in hubs), "(drafts and refusals)")
