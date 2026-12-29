#!/usr/bin/env python3
"""Relation density. Arguments: a by-query JSON response, or a directory of catalog-info.yaml files (needs PyYAML)."""
import collections, json, pathlib, sys

def load(path):
    p = pathlib.Path(path)
    if p.is_file():
        return json.loads(p.read_text())['items']
    import yaml
    return [d for f in sorted(p.rglob('catalog-info.yaml')) if 'templates' not in str(f) for d in yaml.safe_load_all(f.read_text()) if d]

def density(entities):
    kinds = collections.Counter(e['kind'] for e in entities)
    comps = [e for e in entities if e['kind'] == 'Component']
    types = collections.Counter(e['spec'].get('type') for e in comps)
    has = lambda e, *k: any(e['spec'].get(x) for x in k)
    share = lambda n, d: f'{n}/{d} ({100 * n / d:.0f}%)' if d else '0/0'
    print('kinds', dict(kinds)); print('component types', dict(types))
    print('declared:', {k: sum(len(e['spec'][k]) for e in entities if e.get('spec', {}).get(k)) for k in ('dependsOn', 'dependencyOf', 'providesApis', 'consumesApis')},
          'subcomponentOf', sum(1 for e in comps if e['spec'].get('subcomponentOf')))
    for label, group in (('components', comps), ('non-library components', [c for c in comps if c['spec'].get('type') != 'library'])):
        print(f"{label}: declare dependsOn/consumesApis {share(sum(has(c, 'dependsOn', 'consumesApis') for c in group), len(group))}; "
              f"declare a system {share(sum(has(c, 'system') for c in group), len(group))}; owner {share(sum(has(c, 'owner') for c in group), len(group))}")

if __name__ == '__main__':
    for a in sys.argv[1:]:
        print('==', pathlib.Path(a).name); density(load(a))
