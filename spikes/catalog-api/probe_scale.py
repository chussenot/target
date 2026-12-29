#!/usr/bin/env python3
"""Ingest time, page sizes, payload bytes and latency at 10k entities."""
import collections, gzip, json, time, urllib.error
from lib import *
from generate import build

entities = build()
keys = {'Component': [('owner', 1), ('system', 1), ('providesApis', 0), ('consumesApis', 0), ('dependsOn', 0)], 'API': [('owner', 1), ('system', 1)],
        'Resource': [('owner', 1), ('system', 1), ('dependsOn', 0)], 'System': [('owner', 1), ('domain', 1)], 'Domain': [('owner', 1)], 'User': [('memberOf', 0)]}
declared = collections.Counter()
for e in entities:
    for k, single in keys.get(e['kind'], []):
        if v := e['spec'].get(k): declared[k] += 1 if single else len(v)
total = sum(declared.values())
print('entities', len(entities), collections.Counter(e['kind'] for e in entities))
print('declared relations', total, dict(declared))
start = time.time(); mutate(type='full', entities=entities); print(f'applyMutation returned after {time.time()-start:.0f}s')
expected = None
last = None
while True:
    time.sleep(20)
    n = get('/entities/by-query', limit=0)['totalItems']
    rels = sum(len(e.get('relations', [])) for p in pages(limit=2000, fields='relations') for e in p['items'])
    print(f't={time.time()-start:.0f}s entities={n} relation_entries={rels}', flush=True)
    if n == len(entities) and rels == last: break
    last = rels

def scan(label, limit, **extra):
    t = time.time(); size = zipped = count = 0; times = []; cursor = None; refs = []
    while True:
        params = {'limit': limit, **({'cursor': cursor} if cursor else {}), **extra}
        t0 = time.time(); _, body, _ = raw('/entities/by-query', params); times.append(time.time() - t0)
        size += len(body); zipped += len(gzip.compress(body, 6)); d = json.loads(body); count += len(d['items']); cursor = d['pageInfo'].get('nextCursor')
        if not cursor: break
    print(f'{label:28s} limit={limit:<6} requests={len(times):<4} items={count} MB={size/1e6:.1f} gzipMB={zipped/1e6:.2f} total={time.time()-t:.1f}s first={times[0]*1000:.0f}ms maxpage={max(times)*1000:.0f}ms')

for limit in (100, 500, 1000, 5000, 20000): scan('full entities', limit)
ingest_fields = 'kind,apiVersion,metadata.name,metadata.namespace,metadata.uid,metadata.etag,metadata.title,metadata.tags,metadata.annotations,spec,relations'
scan('fields: all but description', 500, fields=ingest_fields)
scan('fields: no spec', 500, fields='kind,metadata.name,metadata.namespace,metadata.title,metadata.tags,relations,spec.type,spec.lifecycle')
scan('full, kind!=User', 500, filter=['kind=component', 'kind=api', 'kind=resource', 'kind=system', 'kind=domain', 'kind=group'])
scan('ordered by name', 500, orderField='metadata.name,asc')
_, body, h = raw('/entities/by-query', {'limit': 500}, gzip=True)
print('server gzip:', h.get('Content-Encoding') or h.get('content-encoding'), len(body), 'bytes on the wire for 500 items')
t = time.time(); _, body, _ = raw('/entities'); print(f'GET /entities (no paging): {len(json.loads(body))} items {len(body)/1e6:.1f} MB {time.time()-t:.1f}s')
items = [e for p in pages(limit=2000) for e in p['items']]
dups = sum(len(e.get('relations', [])) - len({(r['type'], r['targetRef']) for r in e.get('relations', [])}) for e in items)
unsorted = sum([(r['type'], r['targetRef']) for r in e.get('relations', [])] != sorted((r['type'], r['targetRef']) for r in e.get('relations', [])) for e in items)
refs = {ref(e) for e in items}
types = collections.Counter(r['type'] for e in items for r in e.get('relations', []))
dangling = [(ref(e), r['type'], r['targetRef']) for e in items for r in e.get('relations', []) if r['targetRef'] not in refs]
print('relation types', dict(types)); print('duplicate relation entries', dups, '| entities with unsorted relations', unsorted, '| dangling', len(dangling), dangling[:2])
print('definition bytes', sum(len(e['spec'].get('definition', '')) for e in items), 'largest entity bytes', max(len(json.dumps(e)) for e in items))
