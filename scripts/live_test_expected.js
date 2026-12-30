// What the example catalog of backstage/ declares, for scripts/live_test.sh: read from the
// files, so that the live test compares `target coverage` with the catalog as written and
// not with numbers copied from a previous run.
//
//   cd backstage && node ../scripts/live_test_expected.js app-config.yaml catalog/*.yaml
//
// Run from backstage/: `yaml` is resolved from its node_modules. Prints one JSON document:
//
//   entities          how many entities the catalog files declare
//   locations         how many locations app-config.yaml registers (one Location entity each)
//   byKind            the entities by kind, lower case
//   libraries         refs of the components of type `library`
//   dangling          declared dependencies and API uses whose target no file declares
//   severalProviders  APIs that more than one component declares to provide
//
// Refs are `kind:namespace/name`, lower case, as TARGET writes them. Every list is sorted.
'use strict';

const fs = require('node:fs');
const path = require('node:path');
// Resolved from the working directory, backstage/, not from the directory of this file.
const YAML = require(require.resolve('yaml', { paths: [process.cwd()] }));

const [configFile, ...catalogFiles] = process.argv.slice(2);
if (!configFile || catalogFiles.length === 0) {
  console.error('usage: node live_test_expected.js <app-config.yaml> <catalog.yaml>...');
  process.exit(2);
}

// A full ref from what an entity file may write: `name`, `kind:name` or `kind:namespace/name`.
function ref(text, defaultKind, defaultNamespace) {
  const match = /^(?:([^:/]+):)?(?:([^:/]+)\/)?([^:/]+)$/.exec(String(text).trim());
  if (!match) throw new Error(`not an entity ref: ${text}`);
  const kind = match[1] ?? defaultKind;
  const namespace = match[2] ?? defaultNamespace;
  return `${kind}:${namespace}/${match[3]}`.toLowerCase();
}

const entities = catalogFiles
  .flatMap(file => YAML.parseAllDocuments(fs.readFileSync(file, 'utf8')))
  .map(document => document.toJS())
  .filter(entity => entity && entity.kind);

const byKind = {};
const declared = new Set();
for (const entity of entities) {
  const kind = entity.kind.toLowerCase();
  byKind[kind] = (byKind[kind] ?? 0) + 1;
  declared.add(ref(entity.metadata.name, kind, entity.metadata.namespace ?? 'default'));
}

const libraries = [];
const dangling = [];
const providers = new Map();
for (const entity of entities) {
  if (entity.kind !== 'Component') continue;
  const namespace = entity.metadata.namespace ?? 'default';
  const source = ref(entity.metadata.name, 'component', namespace);
  const spec = entity.spec ?? {};
  if (spec.type === 'library') libraries.push(source);
  const uses = [
    ...(spec.dependsOn ?? []).map(target => ['dependsOn', ref(target, 'component', namespace)]),
    ...(spec.providesApis ?? []).map(target => ['providesApi', ref(target, 'api', namespace)]),
    ...(spec.consumesApis ?? []).map(target => ['consumesApi', ref(target, 'api', namespace)]),
  ];
  for (const [relation, target] of uses) {
    if (!declared.has(target)) dangling.push({ source, relation, target });
    if (relation === 'providesApi') {
      providers.set(target, [...(providers.get(target) ?? []), source]);
    }
  }
}

const config = YAML.parse(fs.readFileSync(configFile, 'utf8'));
const locations = (config.catalog?.locations ?? []).map(location =>
  path.basename(location.target),
);
const files = catalogFiles.map(file => path.basename(file));
if (JSON.stringify([...locations].sort()) !== JSON.stringify([...files].sort())) {
  console.error(`the locations of ${configFile} (${locations}) are not the catalog files given (${files})`);
  process.exit(1);
}

const bySource = (a, b) => (a.source + a.target).localeCompare(b.source + b.target);
console.log(
  JSON.stringify({
    entities: entities.length,
    locations: locations.length,
    byKind,
    libraries: libraries.sort(),
    dangling: dangling.sort(bySource),
    severalProviders: [...providers]
      .filter(([, components]) => components.length > 1)
      .map(([api, components]) => ({ ref: api, providers: components.sort() }))
      .sort((a, b) => a.ref.localeCompare(b.ref)),
  }),
);
