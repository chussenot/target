#!/usr/bin/env python3
"""Seeded generator: 10k entities and about 40k declared relations (Backstage emits each twice)."""
import json, random, sys
from lib import ent

def definition(rng, name):
    ops = ''.join(f"""  /{name}/items{i}/{{id}}:
    get:
      operationId: getItem{i}
      summary: Read item {i} of {name}
      parameters:
        - {{name: id, in: path, required: true, schema: {{type: string}}}}
      responses:
        '200': {{description: The item, content: {{application/json: {{schema: {{type: object}}}}}}}}
        '404': {{description: Not found}}
""" for i in range(rng.randint(2, 24)))
    return f'openapi: 3.0.3\ninfo: {{title: {name}, version: 1.0.0}}\npaths:\n{ops}'

def build(seed=1):
    rng = random.Random(seed)
    out, groups = [], [f'group-{i:03d}' for i in range(150)]
    domains = [f'domain-{i:02d}' for i in range(20)]
    systems = [f'system-{i:03d}' for i in range(200)]
    comps = [f'service-{i:05d}' for i in range(6000)]
    apis = [f'api-{i:05d}' for i in range(1500)]
    ress = [f'resource-{i:05d}' for i in range(1500)]
    def meta(e, name):
        e['metadata'].update(description=f'Generated entity {name} used to size catalog payloads.', tags=['generated', rng.choice(['go', 'java', 'rust', 'python'])],
                             annotations={'github.com/project-slug': f'example/{name}', 'backstage.io/techdocs-ref': 'dir:.'})
        return e
    def common(): return {'owner': rng.choice(groups), 'system': rng.choice(systems)}
    out += [meta(ent('Group', g), g) for g in groups]
    out += [meta(ent('User', f'user-{i:03d}', {'memberOf': [rng.choice(groups)]}), 'u') for i in range(630)]
    out += [meta(ent('Domain', d, {'owner': rng.choice(groups)}), d) for d in domains]
    out += [meta(ent('System', s, {'owner': rng.choice(groups), 'domain': rng.choice(domains)}), s) for s in systems]
    # skewed popularity so that hubs exist
    pick = lambda xs, k: list({xs[int(len(xs) * rng.random() ** 2)] for _ in range(k)})
    provides = {}
    for a in apis: provides.setdefault(rng.choice(comps), []).append(a)
    for a in apis[:100]: provides.setdefault(rng.choice(comps), []).append(a)
    for c in comps:
        out.append(meta(ent('Component', c, {**common(), 'providesApis': provides.get(c, []), 'consumesApis': pick(apis, rng.randint(0, 4)),
                        'dependsOn': ['component:' + x for x in pick(comps, rng.randint(0, 1)) if x != c] + ['resource:' + x for x in pick(ress, rng.randint(0, 2))]}), c))
    out += [meta(ent('API', a, {**common(), 'definition': definition(rng, a)}), a) for a in apis]
    out += [meta(ent('Resource', r, {**common(), **({'dependsOn': ['resource:' + rng.choice(ress[:i])]} if i and rng.random() < .2 else {})}), r) for i, r in enumerate(ress)]
    for i in range(20): out[-1 - i]['spec'].setdefault('dependsOn', []).append(f'resource:missing-{i}')
    return out

if __name__ == '__main__':
    json.dump(build(), sys.stdout)
