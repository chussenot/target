// Spike, disposable. Runs the router of the installed @backstage/plugin-proxy-backend against a
// stub upstream and prints what a client receives for a YAML body, a JSON package and a tar body.
// The auth service is a stand-in (a Bearer header passes, anything else is "Missing
// credentials"): real authentication through this proxy was run in the backstage-plugin study.
// Usage: node proxy-check.cjs   (from anywhere inside the repository, node_modules installed)
const http = require('node:http');
const crypto = require('node:crypto');
const express = require('express');
const { createRouter } = require(require('node:path').join(__dirname, '../../node_modules/@backstage/plugin-proxy-backend/dist/service/router.cjs.js'));

const sha = b => crypto.createHash('sha256').update(b).digest('hex');
const yaml = Buffer.from('apiVersion: litmuschaos.io/v1alpha1\nkind: ChaosEngine\nspec:\n  annotationCheck: "true"\n  note: "é ✓"\n');
const tar = Buffer.alloc(10240);
for (let i = 0; i < tar.length; i++) tar[i] = (i * 31 + 7) % 256; // every byte value, NUL included
const pkg = Buffer.from(JSON.stringify({ files: [{ name: 'chaosengine.yaml', sha256: sha(yaml), content: yaml.toString() }] }));
const bodies = {
  '/api/v1/proposal/package.yaml': ['application/yaml; charset=utf-8', yaml, 'pkg.yaml'],
  '/api/v1/proposal/package': ['application/json', pkg, null],
  '/api/v1/proposal/package.tar': ['application/x-tar', tar, 'pkg.tar'],
};

const upstream = http.createServer((req, res) => {
  const hit = bodies[req.url.split('?')[0]];
  if (!hit) { res.writeHead(404).end(); return; }
  const [type, body, name] = hit;
  const headers = {
    'Content-Type': type, 'Content-Length': body.length, 'Cache-Control': 'no-store',
    'X-Request-Id': 'r-1', 'X-Content-Type-Options': 'nosniff', ETag: '"abc"',
  };
  if (name) headers['Content-Disposition'] = `attachment; filename="${name}"`;
  res.writeHead(200, headers).end(body);
});

const silent = { info() {}, debug() {}, warn() {}, error() {}, child() { return silent; } };
const httpAuthService = {
  async credentials(req) {
    if (/^Bearer \S+$/.test(req.headers.authorization ?? '')) return { principal: { type: 'user' } };
    const e = new Error('Missing credentials'); e.name = 'AuthenticationError'; throw e;
  },
};

async function proxyApp(endpoint) {
  const app = express();
  const sub = express.Router();
  const config = {
    getOptionalConfig: k => (k === 'proxy.endpoints' ? { get: () => ({ '/target': endpoint }) } : undefined),
    getOptionalBoolean: () => undefined,
  };
  await createRouter({ config, logger: silent, httpAuthService, httpRouterService: { use: r => sub.use(r), addAuthPolicy() {} } });
  app.use('/api/proxy', sub);
  app.use((err, _req, res, _next) => res.status(err.name === 'AuthenticationError' ? 401 : 500).end(err.message));
  return new Promise(resolve => { const s = app.listen(0, '127.0.0.1', () => resolve(s)); });
}

(async () => {
  await new Promise(r => upstream.listen(0, '127.0.0.1', r));
  const target = `http://127.0.0.1:${upstream.address().port}`;
  // The endpoint of backstage/app-config.yaml, then the same with one allowed header more.
  const asConfigured = { target, credentials: 'require', allowedMethods: ['GET'], headers: { Authorization: 'Bearer upstream-token' } };
  const variants = { 'as configured': asConfigured, 'allowedHeaders: [Content-Disposition]': { ...asConfigured, allowedHeaders: ['Content-Disposition'] } };
  for (const [label, endpoint] of Object.entries(variants)) {
    const server = await proxyApp(endpoint);
    const base = `http://127.0.0.1:${server.address().port}/api/proxy/target`;
    console.log(`\n== proxy endpoint ${label}`);
    for (const [path, [, body]] of Object.entries(bodies)) {
      const res = await fetch(base + path, { headers: { Authorization: 'Bearer user-token', Cookie: 'backstage-auth=x' } });
      const got = Buffer.from(await res.arrayBuffer());
      const kept = ['content-type', 'content-length', 'content-disposition', 'cache-control', 'etag', 'x-request-id', 'x-content-type-options']
        .map(h => `${h}=${res.headers.get(h) ?? '-'}`).join(' | ');
      console.log(`${res.status} ${path}\n   bytes identical: ${got.equals(body)} (${got.length})\n   ${kept}`);
    }
    const anon = await fetch(base + '/api/v1/proposal/package.tar', { headers: { Cookie: 'backstage-auth=x' } });
    console.log(`${anon.status} same URL without an Authorization header, cookie only (what <a href> sends): ${await anon.text()}`);
    const post = await fetch(base + '/api/v1/proposal/package', { method: 'POST', headers: { Authorization: 'Bearer user-token' } });
    console.log(`${post.status} POST`);
    await new Promise(r => server.close(r));
  }
  upstream.close();
})().catch(e => { console.error(e); process.exit(1); });
