#!/usr/bin/env python3
"""Status and body per token for read and write calls. Needs the spike backend on :7107."""
import json, urllib.request, urllib.error

BASE = 'http://localhost:7107/api'
TOKENS = {k: f'spike-{k}-token-not-secret' for k in ('full', 'ro', 'attr', 'noread', 'plugin')}

def call(method, path, token=None, body=None):
    req = urllib.request.Request(BASE + path, method=method, data=None if body is None else json.dumps(body).encode())
    if token: req.add_header('Authorization', f'Bearer {token}')
    if body is not None: req.add_header('Content-Type', 'application/json')
    try:
        with urllib.request.urlopen(req) as r: return r.status, r.read().decode(), dict(r.headers)
    except urllib.error.HTTPError as e: return e.code, e.read().decode(), dict(e.headers)

opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
urllib.request.install_opener(opener)

_, body, _ = call('GET', '/auth/guest/refresh')
TOKENS['guest'] = json.loads(body)['backstageIdentity']['token']
_, body, _ = call('GET', '/catalog/entities/by-query?limit=1&filter=kind=component', TOKENS['full'])
uid = json.loads(body)['items'][0]['metadata']['uid']
reads = [('GET', '/catalog/entities/by-query?limit=3', None), ('GET', '/catalog/entities/by-name/api/default/petstore', None),
         ('POST', '/catalog/entities/by-refs', {'entityRefs': ['api:default/petstore', 'component:default/nope']}),
         ('GET', '/catalog/entity-facets?facet=kind', None), ('GET', '/catalog/locations', None)]
writes = [('POST', '/catalog/refresh', {'entityRef': 'component:default/searcher'}),
          ('POST', '/catalog/locations?dryRun=false', {'type': 'url', 'target': 'http://localhost:7108/x.yaml'}),
          ('POST', '/catalog/validate-entity', {'location': 'url:http://x/y', 'entity': {'apiVersion': 'backstage.io/v1alpha1', 'kind': 'Component', 'metadata': {'name': 'a'}, 'spec': {'type': 's', 'lifecycle': 'l', 'owner': 'o'}}}),
          ('DELETE', '/catalog/entities/by-uid/00000000-0000-0000-0000-000000000000', None)]
for name in ('ro', 'attr', 'noread', 'guest', 'plugin', 'full', None, 'bogus'):
    tok = TOKENS.get(name) if name != 'bogus' else 'wrong-token-value'
    print(f'## token={name}')
    calls = reads + writes if name not in (None, 'bogus') else reads[:1]
    for m, p, b in calls:
        s, text, _ = call(m, p, tok, b)
        if m == 'GET' and 'by-query' in p and s == 200:
            d = json.loads(text); text = f"totalItems={d['totalItems']} items={[e['kind'] for e in d['items']]} pageInfo={list(d['pageInfo'])}"
        elif 'facets' in p and s == 200: text = json.dumps(json.loads(text)['facets'])
        print(f'{s} {m} {p} :: {text[:230]}')
