#!/usr/bin/env python3
"""Early data check (throwaway): how densely is the real catalog wired?

    BACKSTAGE_URL=https://backstage.example.com BACKSTAGE_TOKEN=... python3 precheck.py

Read-only (GET by-query). Prints aggregate counts only: no entity names, owners or URLs.
Custom component type names and relation type names are printed; redact them if sensitive.
"""
import collections, json, os, sys, urllib.parse, urllib.request

KINDS = {'component', 'api', 'resource', 'system', 'domain', 'group', 'user'}
DEP = {'dependsOn', 'consumesApi'}


def ref(e):
    return f"{e['kind']}:{e['metadata'].get('namespace', 'default')}/{e['metadata']['name']}".lower()


def fetch(base, token):
    params = {'limit': '500', 'fields': 'kind,metadata.name,metadata.namespace,spec.type,relations'}
    query = dict(params)
    while True:
        req = urllib.request.Request(f'{base}/api/catalog/entities/by-query?{urllib.parse.urlencode(query)}',
                                     headers={'Authorization': f'Bearer {token}'})
        with urllib.request.urlopen(req, timeout=60) as response:
            page = json.load(response)
        yield from page['items']
        cursor = page['pageInfo'].get('nextCursor')
        if not cursor:
            return
        query = {**params, 'cursor': cursor}


def report(entities):
    by_ref = {ref(e): e for e in entities}
    share = lambda n, d: f'{n}/{d} ({100 * n / d:.0f}%)' if d else '0/0'
    kinds = collections.Counter(e['kind'] for e in by_ref.values())
    types = collections.Counter(e.get('spec', {}).get('type') for e in by_ref.values() if e['kind'] == 'Component')
    relations = collections.Counter()
    out, into, dangling, providers = set(), set(), 0, collections.Counter()
    for source, e in by_ref.items():
        for r in e.get('relations', []):
            kind, target = r['type'], r['targetRef'].lower()
            relations[kind] += 1
            exists = target in by_ref
            if not exists and target.split(':')[0] in KINDS:
                dangling += 1
            if not exists or source == target:
                continue
            if kind in DEP:
                out.add(source)
                into.add(target)
            if kind == 'providesApi':
                into.add(source)   # the API requires this component
                out.add(target)
                providers[target] += 1
    comps = [r for r, e in by_ref.items() if e['kind'] == 'Component']
    apis = [r for r, e in by_ref.items() if e['kind'] == 'API']
    consumed = {r for r in apis if any(x['type'] == 'apiConsumedBy' for x in by_ref[r].get('relations', []))}
    print('entities by kind:', dict(sorted(kinds.items())))
    print('component types:', dict(types.most_common(20)))
    print('relations by type:', dict(sorted(relations.items())))
    print('components with an outgoing dependency edge:', share(sum(c in out for c in comps), len(comps)))
    print('components with an incoming dependency edge:', share(sum(c in into for c in comps), len(comps)))
    print('components with no dependency edge at all:', share(sum(c not in out | into for c in comps), len(comps)))
    print('APIs without provider:', share(sum(a not in providers for a in apis), len(apis)))
    print('APIs without consumer:', share(sum(a not in consumed for a in apis), len(apis)))
    print('APIs with several providers:', share(sum(providers[a] > 1 for a in apis), len(apis)))
    print('dangling relations:', dangling)


if __name__ == '__main__':
    entities = list(fetch(os.environ['BACKSTAGE_URL'].rstrip('/'), os.environ['BACKSTAGE_TOKEN']))
    if not entities:
        sys.exit('empty catalog response: check the token permission (catalog.entity.read)')
    report(entities)
