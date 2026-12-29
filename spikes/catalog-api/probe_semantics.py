#!/usr/bin/env python3
"""Loads hand-made edge cases and prints the relations Backstage emits for them."""
import json, time, urllib.error
from lib import *

C, A, R = 'Component', 'API', 'Resource'
cases = [
    ent('Group', 'Team-A'),
    ent(C, 'Orders-Service', {'owner': 'Group:default/Team-A', 'system': 'Shop', 'dependsOn': ['Resource:Orders-DB', 'component:billing', 'resource:default/missing-db'],
                             'consumesApis': ['payments', 'api:default/missing-api'], 'providesApis': ['orders']}),
    ent(C, 'billing', {'providesApis': ['payments'], 'dependencyOf': ['component:default/orders-service']}),
    ent(C, 'billing-v2', {'providesApis': ['payments'], 'owner': 'nobody'}),
    ent(C, 'worker', {'subcomponentOf': 'billing', 'dependsOn': ['component:default/worker', 'api:default/payments', 'group:default/team-a']}),
    ent(C, 'selfish', {'providesApis': ['orders'], 'consumesApis': ['orders']}),
    ent(C, 'no-kind-prefix', {'dependsOn': ['billing']}),
    ent(C, 'other-ns', {'dependsOn': ['component:billing']}, namespace='Infra'),
    ent(A, 'payments'), ent(A, 'orders'),
    ent(R, 'orders-db', {'dependsOn': ['resource:default/storage'], 'dependencyOf': ['component:default/billing']}),
    ent(R, 'storage'),
    ent('System', 'shop', {'owner': 'team-a', 'domain': 'retail'}),
    ent('Widget', 'thing'),
]
mutate(type='full', entities=cases)
time.sleep(8)
items = [e for p in pages(limit=100) for e in p['items']]
for e in sorted(items, key=ref):
    print(ref(e), f"(name as stored: {e['metadata']['name']})")
    for r in e.get('relations', []): print('    ', r['type'], r['targetRef'])
print('missing from catalog:', sorted({f"{c['kind']}:{c['metadata'].get('namespace','default')}/{c['metadata']['name']}".lower() for c in cases} - {ref(e) for e in items}))
with open('samples/entity-with-relations.json', 'w') as f:
    json.dump(next(e for e in items if ref(e) == 'component:default/orders-service'), f, indent=2)
print('keys:', sorted(items[0].keys()), sorted(items[0]['metadata'].keys()))
q = get('/entities/by-query', limit=2, fields='kind,metadata.name,metadata.namespace,relations,spec.type', orderField='metadata.name,asc')
json.dump(q, open('samples/by-query-page.json', 'w'), indent=2)
for f in ['metadata.annotations.backstage.io/managed-by-location', 'metadata.annotations', 'spec']:
    print(f, '->', json.dumps(get('/entities/by-query', limit=1, fields=f)['items'][0])[:200])
try: raw('/entities/by-query', {'limit': 1, 'fields': 'relations[0]'})
except urllib.error.HTTPError as e: print('array field', e.code)
