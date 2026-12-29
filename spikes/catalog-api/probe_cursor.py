#!/usr/bin/env python3
"""Cursor behaviour when the catalog changes between pages, and order stability."""
import base64, json, time, urllib.error
from lib import *

def names(items): return [e['metadata']['name'] for e in items]
def reset():
    mutate(type='full', entities=[ent('Component', f'svc-{i:02d}') for i in range(10, 30)]); time.sleep(8)

def scenario(label, order):
    reset()
    extra = {'orderField': order} if order else {}
    before = [ref(e) for p in pages(limit=100, **extra) for e in p['items']]
    first = get('/entities/by-query', limit=5, **extra)
    seen = first['items']
    uid_order = names(e for p in pages(limit=100) for e in p['items'])
    # remove one seen and one unseen, add one sorting first and one last, update one unseen
    gone_seen, gone_unseen = seen[1]['metadata']['name'], [n for n in sorted(uid_order) if n not in names(seen)][3]
    mutate(type='delta', removed=[ent('Component', gone_seen), ent('Component', gone_unseen)],
           added=[ent('Component', 'aaa-new'), ent('Component', 'zzz-new'), ent('Component', 'svc-29', {'lifecycle': 'deprecated'})])
    time.sleep(10)
    cursor, totals = first['pageInfo'].get('nextCursor'), [first['totalItems']]
    decoded = json.loads(base64.b64decode(cursor))
    while cursor:
        d = get('/entities/by-query', limit=5, cursor=cursor)
        seen += d['items']; totals.append(d['totalItems']); cursor = d['pageInfo'].get('nextCursor')
    now = names(e for p in pages(limit=100) for e in p['items'])
    got = names(seen)
    print(f'## {label}\n cursor fields: {decoded}\n returned={len(got)} unique={len(set(got))} now={len(now)} totalItems per page={totals}')
    print(' removed-after-seen still in result:', gone_seen in got, '| removed-before-seen in result:', gone_unseen in got)
    print(' present now but missing from result:', sorted(set(now) - set(got)), '| fresh totalItems:', get('/entities/by-query', limit=0)['totalItems'])

for label, order in (('default order', None), ('orderField=metadata.name', 'metadata.name,asc'), ('orderField=metadata.uid', 'metadata.uid,asc')):
    scenario(label, order)

print('## order stability')
reset()
runs = [[ref(e) for p in pages(limit=7) for e in p['items']] for _ in range(3)]
print(' same order across 3 runs:', runs[0] == runs[1] == runs[2], '| sorted by name:', runs[0] == sorted(runs[0]))
u1 = {ref(e): e['metadata']['uid'] for p in pages(limit=100) for e in p['items']}
e1 = {ref(e): e['metadata']['etag'] for p in pages(limit=100) for e in p['items']}
ordered_uids = [u1[r] for r in runs[0]]
print(' default order == uid order:', ordered_uids == sorted(ordered_uids))
mutate(type='delta', removed=[ent('Component', 'svc-10')]); time.sleep(4)
mutate(type='delta', added=[ent('Component', 'svc-10'), ent('Component', 'svc-11', {'lifecycle': 'x'})]); time.sleep(8)
items = {ref(e): e for p in pages(limit=100) for e in p['items']}
print(' uid kept after delete+re-add:', items['component:default/svc-10']['metadata']['uid'] == u1['component:default/svc-10'],
      '| uid kept after update:', items['component:default/svc-11']['metadata']['uid'] == u1['component:default/svc-11'],
      '| etag changed after update:', items['component:default/svc-11']['metadata']['etag'] != e1['component:default/svc-11'],
      '| etag of untouched unchanged:', items['component:default/svc-12']['metadata']['etag'] == e1['component:default/svc-12'])
for p in ({'limit': -1}, {'limit': 'abc'}, {'cursor': 'bm9wZQ=='}, {'limit': 100000}, {'offset': 5, 'limit': 2}, {'totalItems': 'exclude', 'limit': 1}):
    try:
        d = get('/entities/by-query', **p); print(p, '->', len(d['items']), 'items, totalItems', d['totalItems'])
    except urllib.error.HTTPError as e: print(p, '->', e.code, json.loads(e.read())['error']['message'][:120])
print(' no limit ->', len(get('/entities/by-query')['items']))
# orderField on a field some entities lack
mutate(type='delta', added=[{**ent('Component', 'titled'), 'metadata': {'name': 'titled', 'title': 'T'}}]); time.sleep(8)
d = get('/entities/by-query', orderField='metadata.title,asc', limit=100)
print('orderField=metadata.title returns', len(d['items']), 'of', get('/entities/by-query', limit=0)['totalItems'], '(totalItems', d['totalItems'], ')')
