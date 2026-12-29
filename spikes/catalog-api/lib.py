"""Small helpers for the probes. Talks to the spike backend on :7107 with the read-only token."""
import json, os, time, urllib.request, urllib.parse

BASE = 'http://localhost:7107/api/catalog'
TOKEN = 'spike-ro-token-not-secret'
CTL = os.environ.get('SPIKE_CTL', 'ctl')  # same directory the backend watches: <scratch-dir>/ctl
_open = urllib.request.build_opener(urllib.request.ProxyHandler({})).open

def raw(path, params=None, token=TOKEN, gzip=False):
    url = BASE + path + ('?' + urllib.parse.urlencode(params, doseq=True) if params else '')
    req = urllib.request.Request(url, headers={'Authorization': f'Bearer {token}', **({'Accept-Encoding': 'gzip'} if gzip else {})})
    with _open(req) as r: return r.status, r.read(), dict(r.headers)

def get(path, **params): return json.loads(raw(path, params)[1])

def pages(**params):
    d = get('/entities/by-query', **params); yield d
    while c := d['pageInfo'].get('nextCursor'):
        d = get('/entities/by-query', cursor=c, **{k: v for k, v in params.items() if k in ('limit', 'fields')}); yield d

def ref(e): return f"{e['kind']}:{e['metadata'].get('namespace', 'default')}/{e['metadata']['name']}".lower()

def mutate(**m):
    path = f'{CTL}/{time.time_ns()}.json'
    with open(path + '.tmp', 'w') as f: json.dump(m, f)
    os.rename(path + '.tmp', path)
    while os.path.exists(path): time.sleep(0.2)

def ent(kind, name, spec=None, namespace=None):
    base = {'Component': {'type': 'service', 'lifecycle': 'production', 'owner': 'team-a'},
            'API': {'type': 'openapi', 'lifecycle': 'production', 'owner': 'team-a', 'definition': 'openapi: 3.0.0'},
            'Resource': {'type': 'database', 'owner': 'team-a'}, 'Group': {'type': 'team', 'children': []}}
    md = {'name': name, **({'namespace': namespace} if namespace else {})}
    return {'apiVersion': 'backstage.io/v1alpha1', 'kind': kind, 'metadata': md, 'spec': {**base.get(kind, {}), **(spec or {})}}
