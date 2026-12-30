// Spike, disposable. Runs KubernetesFanOutHandler of @backstage/plugin-kubernetes-backend with a
// recording fetcher and prints the label selector, the namespace and the clusters it asks for.
// Usage: node k8s-rule-check.cjs <dir holding the unpacked npm tarballs>
//   <dir>/plugin-kubernetes-backend-0.22.0/package and <dir>/plugin-kubernetes-common-0.10.0/package
const path = require('node:path');
const Module = require('node:module');
const dir = path.resolve(process.argv[2]);
const common = path.join(dir, 'plugin-kubernetes-common-0.10.0/package/dist/catalog-entity-constants.cjs.js');
const resolve = Module._resolveFilename;
Module._resolveFilename = function (request, ...rest) {
  // The handler reads two constants of the common package and nothing else of it.
  return request === '@backstage/plugin-kubernetes-common' ? common : resolve.call(this, request, ...rest);
};
const backend = path.join(dir, 'plugin-kubernetes-backend-0.22.0/package/dist');
const { KubernetesFanOutHandler } = require(path.join(backend, 'service/KubernetesFanOutHandler.cjs.js'));
const { SingleTenantServiceLocator } = require(path.join(backend, 'service-locator/SingleTenantServiceLocator.cjs.js'));

const clusters = [{ name: 'prd-eu', authMetadata: {}, skipMetricsLookup: true }, { name: 'stg-eu', authMetadata: {}, skipMetricsLookup: true }];
const cases = {
  'none': {},
  'id': { 'backstage.io/kubernetes-id': 'checkout-svc' },
  'id + namespace': { 'backstage.io/kubernetes-id': 'checkout-svc', 'backstage.io/kubernetes-namespace': 'shop' },
  'selector': { 'backstage.io/kubernetes-label-selector': 'app=basket,tier in (web,api)' },
  'id + selector': { 'backstage.io/kubernetes-id': 'checkout-svc', 'backstage.io/kubernetes-label-selector': 'app=basket' },
  'id + empty selector': { 'backstage.io/kubernetes-id': 'checkout-svc', 'backstage.io/kubernetes-label-selector': '' },
  'empty id': { 'backstage.io/kubernetes-id': '' },
  'namespace only': { 'backstage.io/kubernetes-namespace': 'shop' },
  'empty namespace': { 'backstage.io/kubernetes-id': 'checkout-svc', 'backstage.io/kubernetes-namespace': '' },
  'cluster': { 'backstage.io/kubernetes-id': 'checkout-svc', 'backstage.io/kubernetes-cluster': 'prd-eu' },
  'unknown cluster': { 'backstage.io/kubernetes-id': 'checkout-svc', 'backstage.io/kubernetes-cluster': 'nowhere' },
};

(async () => {
  for (const [label, annotations] of Object.entries(cases)) {
    const calls = [];
    const handler = new KubernetesFanOutHandler({
      logger: { info() {}, debug() {}, warn() {} },
      fetcher: { fetchObjectsForService: async p => { calls.push(p); return { errors: [], responses: [] }; } },
      serviceLocator: new SingleTenantServiceLocator({ getClusters: async () => clusters }),
      customResources: [],
      authStrategy: { getCredential: async () => ({ type: 'anonymous' }) },
    });
    await handler.getKubernetesObjectsByEntity(
      { entity: { kind: 'Component', metadata: { name: 'checkout', namespace: 'default', annotations } }, auth: {} },
      { credentials: {} },
    );
    const first = calls[0] ?? {};
    console.log(`${label.padEnd(20)} selector=${JSON.stringify(first.labelSelector)} namespace=${JSON.stringify(first.namespace)} clusters=${JSON.stringify(calls.map(c => c.clusterDetails.name))}`);
  }
})().catch(e => { console.error(e); process.exit(1); });
