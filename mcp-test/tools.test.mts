// The tools of TARGET as an agent reaches them: a standard MCP client, the MCP Actions backend of
// the Backstage test application, the backend plugin and `target serve`, all real. Run by
// `scripts/mcp_test.sh` (`mise run mcp-test`), which starts the application. Each test is named
// after a scenario of the spec `agent-tools`.
import assert from 'node:assert/strict';
import { after, before, test } from 'node:test';
import type { Client } from '@modelcontextprotocol/sdk/client/index.js';
import {
  call,
  connect,
  fromService,
  requestsOfTheService,
  serveCatalog,
  serveSnapshot,
  settings,
  startService,
  stopAll,
  until,
} from './support.mts';

const TOOLS = [
  'target.find-path',
  'target.get-coverage',
  'target.get-dossier',
  'target.get-neighbourhood',
  'target.get-snapshot',
  'target.list-targets',
];
const BUDGET = 30_000;

/** The answer of a tool, which must be one, without what the plugin adds to it. */
async function answerOf(client: Client, name: string, args: Record<string, unknown> = {}) {
  const { isError, text, answer } = await call(client, name, args);
  assert.equal(isError, false, text);
  // The two copies of the MCP Actions backend, one of which the budget counts.
  assert.deepEqual(JSON.parse(text), answer);
  assert.ok(text.length <= BUDGET, `${name}: ${text.length} characters`);
  const { cut, listLimit, ...document } = answer!;
  return { cut, listLimit, document };
}


before(async () => {
  await serveCatalog('workload-hints');
  await startService();
});
after(stopAll);

// "Ten read-only tools". The list grows with the tasks of the change.
test('Discovery by a standard client', async () => {
  const client = await connect(settings.tokens.agent);
  const { tools } = await client.listTools();
  assert.deepEqual(tools.map(tool => tool.name).sort(), TOOLS);
  for (const tool of tools) {
    assert.equal(tool.annotations?.readOnlyHint, true, tool.name);
    assert.equal(tool.annotations?.destructiveHint, false, tool.name);
  }
  await client.close();
});

// "Credentials required".
test('Anonymous call', async () => {
  const requests = requestsOfTheService();
  await assert.rejects(connect(), /401|unauthorized/i);
  await assert.rejects(connect('a token nobody gave'), /401|unauthorized/i);
  assert.equal(requestsOfTheService(), requests);
});

// "Static token restricted to the plugins it needs".
test('Token of an agent', async () => {
  const client = await connect(settings.tokens.agent);
  const { isError, text, answer } = await call(client, 'target.get-snapshot');
  assert.equal(isError, false, text);
  assert.deepEqual(answer, await fromService('/api/v1/snapshots'));
  await client.close();

  const catalog = await fetch(`${settings.backendUrl}/api/catalog/entities`, {
    headers: { Authorization: `Bearer ${settings.tokens.agent}` },
  });
  assert.equal(catalog.status, 403);
});

test('Token without the plugin', async () => {
  const requests = requestsOfTheService();
  const client = await connect(settings.tokens.mcpOnly);
  assert.deepEqual((await client.listTools()).tools, []);
  assert.equal((await call(client, 'target.get-snapshot')).isError, true);
  assert.equal(requestsOfTheService(), requests);
  await client.close();
});

// "Snapshot named and pinned".
test('Snapshot gone', async () => {
  const client = await connect(settings.tokens.agent);
  const { isError, text } = await call(client, 'target.get-snapshot', {
    snapshot: '0'.repeat(64),
  });
  assert.equal(isError, true);
  assert.match(text, /^NotFoundError: Refine .*get-snapshot/);
  assert.ok(!text.includes(settings.serviceAddress));
  await client.close();
});

// From here on each test names the catalog it needs.
test('Pinned across a refresh', async () => {
  const client = await connect(settings.tokens.agent);
  const first = (await call(client, 'target.get-snapshot')).answer?.snapshot;
  assert.match(first.id, /^[0-9a-f]{64}$/);
  assert.ok(first.firstIngestedAt);

  await serveCatalog('workload-hints-changed');
  const second = await until('the service has refreshed', async () => {
    const { answer } = await call(client, 'target.get-snapshot');
    return answer && answer.snapshot.id !== first.id ? answer.snapshot : undefined;
  });

  const pinned = (await call(client, 'target.get-snapshot', { snapshot: first.id })).answer;
  assert.equal(pinned?.snapshot.id, first.id);
  assert.notEqual(second.id, first.id);
  await client.close();
});

// "Nothing cut silently".
test('Next page: following the cursors gives every target of star once', async () => {
  await serveSnapshot('star');
  const client = await connect(settings.tokens.agent);
  const whole = (await fromService('/api/v1/targets?limit=500')) as any;

  const refs: string[] = [];
  let cursor: string | undefined;
  do {
    const { document } = await answerOf(client, 'target.list-targets', {
      limit: 2,
      ...(cursor && { cursor }),
    });
    assert.equal(document.data.matched, whole.data.targets.length);
    refs.push(...document.data.targets.map((target: any) => target.ref));
    cursor = document.data.nextCursor;
  } while (cursor);

  assert.ok(refs.length > 2);
  assert.deepEqual(refs, whole.data.targets.map((target: any) => target.ref));
  await client.close();
});

// "Errors that say what to do".
test('Unknown entity', async () => {
  await serveSnapshot('star');
  const client = await connect(settings.tokens.agent);
  const { isError, text } = await call(client, 'target.get-dossier', {
    ref: 'component:default/nope',
  });
  assert.equal(isError, true);
  assert.match(text, /^NotFoundError: Refine .*not in the snapshot/);
  await client.close();
});

// "One tool reads one route": these two are never reduced on a small catalog.
test('Neighbourhood and path on linear-chain and bridge', async () => {
  const client = await connect(settings.tokens.agent);
  const cases = [
    ['linear-chain', 'component:default/b', 'component:default/a', 'component:default/d'],
    ['bridge', 'component:default/l1', 'component:default/l1', 'component:default/r3'],
  ];
  for (const [fixture, ref, from, to] of cases) {
    await serveSnapshot(fixture);
    for (const direction of ['dependents', 'dependencies', 'both']) {
      const { document, cut } = await answerOf(client, 'target.get-neighbourhood', {
        ref,
        direction,
        depth: 2,
      });
      assert.deepEqual(
        document,
        await fromService(
          `/api/v1/graph/neighborhood?ref=${ref}&direction=${direction}&depth=2&limit=100`,
        ),
      );
      assert.equal(document.data.truncatedBy.includes('limit'), false);
      assert.deepEqual(cut, []);
    }
    const { document } = await answerOf(client, 'target.find-path', { from, to });
    assert.deepEqual(document, await fromService(`/api/v1/graph/path?from=${from}&to=${to}`));
    assert.equal(document.data.found, true);
    const back = await answerOf(client, 'target.find-path', { from: to, to: from });
    assert.equal(back.document.data.found, false);
  }
  await client.close();
});

// "Budget of an answer" and "Nothing cut silently", on the largest catalog there is.
test('List the service shortened, in an answer the budget lowered', async () => {
  await serveSnapshot('real-catalog');
  const client = await connect(settings.tokens.agent);

  // The target with 93 transitive dependents: 75,886 characters with its whole lists.
  const ref = 'api:default/api-0047';
  const { document, listLimit } = await answerOf(client, 'target.get-dossier', {
    ref,
    listLimit: 10,
  });
  assert.deepEqual(listLimit, {
    parameter: 'listLimit',
    applied: 5,
    loweredByBudget: true,
  });
  assert.equal(document.impact.transitive.count, 93);
  assert.equal(document.impact.transitive.entities.length, 5);

  const coverage = await answerOf(client, 'target.get-coverage', { listLimit: 100 });
  assert.equal(coverage.listLimit.loweredByBudget, true);
  const whole = (await fromService('/api/v1/coverage')) as any;
  const path = 'data.dependencyEdges.componentsWithoutEdge.entities';
  const { count } = whole.data.dependencyEdges.componentsWithoutEdge;
  assert.deepEqual(
    coverage.cut.find((cut: any) => cut.path === path),
    { path, returned: coverage.listLimit.applied, total: count },
  );

  const page = await answerOf(client, 'target.list-targets', { limit: 25 });
  assert.equal(page.document.data.targets.length, page.listLimit.applied);
  await client.close();
});

// "Budget of an answer": a path is never shortened.
test('Long path', async () => {
  await serveSnapshot('real-catalog');
  const client = await connect(settings.tokens.agent);
  const { document } = await answerOf(client, 'target.find-path', {
    from: 'api:default/api-0044',
    to: 'api:default/api-0190',
  });
  assert.equal(document.data.length, 14);
  assert.equal(document.data.nodes.length, 15);
  assert.equal(document.data.edgeIds.length, 14);
  await client.close();
});
