// The tools of TARGET as an agent reaches them: a standard MCP client, the MCP Actions backend of
// the Backstage test application, the backend plugin and `target serve`, all real. Run by
// `scripts/mcp_test.sh` (`mise run mcp-test`), which starts the application. Each test is named
// after a scenario of the spec `agent-tools`.
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import { after, before, test } from 'node:test';
import type { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { misplaced } from '../plugins/backstage-plugin-target-backend/src/__testUtils__/partOf.ts';
import {
  call,
  connect,
  fromService,
  requestsOfTheService,
  routeOf,
  serveCatalog,
  serveSnapshot,
  settings,
  signIn,
  startService,
  stopAll,
  until,
} from './support.mts';

const TOOLS = [
  'target.find-path',
  'target.get-coverage',
  'target.get-dossier',
  'target.get-neighbourhood',
  'target.get-proposal',
  'target.get-snapshot',
  'target.list-proposals',
  'target.list-results',
  'target.list-targets',
  'target.simulate-removal',
];
const BUDGET = 30_000;
/** The proposal `complete`, which a directory holds alone. */
const PROPOSALS = path.join(settings.work, 'proposals');
const COMPLETE = 'tgt-hub-selector-97126965a5';

/** What stands at a path such as `data.findings[0].findings`. */
function at(document: any, place: string): any {
  return place
    .split(/[.[\]]+/)
    .filter(Boolean)
    .reduce((value, name) => value[name], document);
}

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

/**
 * Two answers read at the same refresh. The service reads the catalog again twice a second, and
 * `snapshot.lastSeenAt` moves each time: a pair read on both sides of a refresh is read again, so
 * that the comparison leaves no field out.
 */
async function atOneRefresh<A, B>(
  one: () => Promise<A>,
  other: () => Promise<B>,
  lastSeen: (answer: any) => unknown = answer => (answer.document ?? answer).snapshot?.lastSeenAt,
): Promise<[A, B]> {
  for (let attempt = 1; ; attempt += 1) {
    const pair: [A, B] = [await one(), await other()];
    if (lastSeen(pair[0]) === lastSeen(pair[1])) {
      return pair;
    }
    assert.ok(attempt < 10, 'no two answers at one refresh in 10 attempts');
  }
}

/**
 * One call and the answer of its route. Every value of the tool is at its place in the route, and
 * the total of each list that was cut is the one the route gives.
 */
async function sameAsRoute(
  client: Client,
  name: string,
  args: Record<string, unknown>,
  route: string,
  parameters: Record<string, unknown> = args,
) {
  const [answer, whole] = await atOneRefresh(
    () => answerOf(client, name, args),
    () => fromService(routeOf(route, parameters)) as Promise<any>,
  );
  assert.deepEqual(misplaced(answer.document, whole), [], name);
  for (const { path: place, returned, total } of answer.cut ?? []) {
    const list = at(whole, place);
    const beside = place.endsWith('.sample') && at(whole, place.replace(/\.sample$/, '')).total;
    assert.equal(total, beside === false ? list.length : beside, `${name}: ${place}`);
    assert.equal(at(answer.document, place).length, returned, `${name}: ${place}`);
  }
  return { ...answer, whole };
}

before(async () => {
  await serveCatalog('workload-hints');
  await startService(PROPOSALS);
});
after(stopAll);

// "Ten read-only tools".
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

test('Nothing served beside the instance', async () => {
  const { paths } = JSON.parse(
    fs.readFileSync(new URL('../openapi/target.openapi.json', import.meta.url), 'utf8'),
  );
  const routes = Object.keys(paths);
  assert.ok(routes.length > 0);
  // The routes of the service, those of the plugin, and where an MCP server usually stands.
  const urls = [
    ...[...routes, '/', '/mcp', '/sse', '/api/v1/mcp'].map(
      route => `http://${settings.serviceAddress}${route}`,
    ),
    ...['', '/', '/mcp', '/sse', '/v1', '/api/v1/targets'].map(
      route => `${settings.backendUrl}/api/target${route}`,
    ),
  ];
  for (const url of urls) {
    const response = await fetch(url, {
      method: 'POST',
      headers: {
        Authorization: `Bearer ${url.includes(settings.serviceAddress) ? settings.tokens.api : settings.tokens.agent}`,
        Accept: 'application/json, text/event-stream',
        'Content-Type': 'application/json',
      },
      body: JSON.stringify({
        jsonrpc: '2.0',
        id: 1,
        method: 'initialize',
        params: {
          protocolVersion: '2025-06-18',
          capabilities: {},
          clientInfo: { name: 'target-mcp-test', version: '0' },
        },
      }),
    });
    assert.ok([404, 405, 413].includes(response.status), `${url}: ${response.status}`);
    assert.doesNotMatch(await response.text(), /"jsonrpc"/, url);
  }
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
  const { document, whole } = await sameAsRoute(client, 'target.get-snapshot', {}, '/api/v1/snapshots');
  assert.deepEqual(document, whole);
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

// "Read permission of a user": permissions are off in the test application, so every user may read.
test('Allowed user', async () => {
  const client = await connect(await signIn());
  const { document } = await answerOf(client, 'target.get-snapshot');
  const { snapshot } = (await fromService('/api/v1/snapshots')) as any;
  assert.equal(document.snapshot.id, snapshot.id);
  await client.close();
});

// "Whole graph for every allowed caller".
test('Two callers', async () => {
  const user = await connect(await signIn());
  const agent = await connect(settings.tokens.agent);
  const args = { ref: 'component:default/hub-selector' };
  const [ofUser, ofAgent] = await atOneRefresh(
    () => answerOf(user, 'target.get-dossier', args),
    () => answerOf(agent, 'target.get-dossier', args),
  );
  assert.deepEqual(ofUser, ofAgent);
  await user.close();
  await agent.close();
});

// "Questions answered by a workflow".
test('From a list to a proposal', async () => {
  const client = await connect(settings.tokens.agent);
  const { snapshot } = (await answerOf(client, 'target.get-snapshot')).document;
  const pinned = { snapshot: snapshot.id };
  const listed = await answerOf(client, 'target.list-targets', {
    sort: '-blast-radius',
    ...pinned,
  });
  const [{ ref }] = listed.document.data.targets;
  const answers = [listed.document];
  for (const [name, args] of [
    ['target.get-dossier', { ref }],
    ['target.get-neighbourhood', { ref }],
    ['target.simulate-removal', { remove: [ref] }],
    ['target.get-proposal', { ref }],
  ] as const) {
    answers.push((await answerOf(client, name, { ...args, ...pinned })).document);
  }
  for (const answer of answers) {
    assert.equal(answer.snapshot.id, snapshot.id);
  }
  const { data } = answers.at(-1)!;
  assert.ok(
    data.outcome === 'draft'
      ? data.proposal.origin.snapshotId === snapshot.id
      : data.outcome === 'refusal' && data.reason,
  );
  await client.close();
});

// "One tool reads one route" and "Budget of an answer", for the proposals.
test('Stored proposal `complete`, served alone', async () => {
  const client = await connect(settings.tokens.agent);
  const { document } = await sameAsRoute(client, 'target.list-proposals', {}, '/api/v1/proposals');
  assert.deepEqual(document.data.proposals.map((proposal: any) => proposal.id), [COMPLETE]);
  assert.equal(document.data.proposals[0].completeness.outcome, 'complete');
  assert.deepEqual(document.data.duplicates, []);

  const stored = await sameAsRoute(client, 'target.get-proposal', { id: COMPLETE }, '/api/v1/proposal');
  assert.deepEqual(stored.document, stored.whole);
  assert.equal(stored.document.data.proposal.id, COMPLETE);

  const results = await answerOf(client, 'target.list-results', { proposal: COMPLETE });
  assert.deepEqual(results.document, await fromService(`/api/v1/results?proposal=${COMPLETE}`));
  assert.deepEqual(results.document.data.results, []);

  const unknown = await call(client, 'target.get-proposal', { id: 'tgt-nope-0000000000' });
  assert.equal(unknown.isError, true);
  assert.match(unknown.text, /^NotFoundError: Refine .*list-proposals/);
  await client.close();
});

test('Stored proposal over the budget', async () => {
  const directory = path.join(settings.work, 'proposals-large');
  fs.mkdirSync(directory);
  const complete = fs.readFileSync(path.join(PROPOSALS, 'complete.yaml'), 'utf8');
  const [line] = complete.match(/^  constraints:\n/m)!;
  const constraints = Array.from(
    { length: 400 },
    (_, index) => `  - Constraint ${index} ${'x'.repeat(80)}.\n`,
  );
  fs.writeFileSync(
    path.join(directory, 'large.yaml'),
    complete.replace(line, line + constraints.join('')),
  );
  await startService(directory);
  const size = JSON.stringify(await fromService(`/api/v1/proposal?id=${COMPLETE}`)).length;
  assert.ok(size > BUDGET);

  const client = await connect(settings.tokens.agent);
  const { isError, text } = await call(client, 'target.get-proposal', { id: COMPLETE });
  assert.equal(isError, true);
  assert.ok(text.includes(` ${size} characters`), text);
  assert.match(text, /`GET \/api\/v1\/proposal`/);
  assert.doesNotMatch(text, /Constraint|xxx/);
  // What the error says still answers.
  const { document } = await answerOf(client, 'target.list-proposals');
  assert.equal(document.data.proposals[0].id, COMPLETE);
  await client.close();
});

test('A service without a proposals directory', async () => {
  await startService();
  const client = await connect(settings.tokens.agent);
  for (const [name, args, route] of [
    ['target.list-proposals', {}, '/api/v1/proposals'],
    ['target.list-results', { proposal: COMPLETE }, '/api/v1/results'],
  ] as const) {
    const { document } = await sameAsRoute(client, name, args, route);
    assert.match(document.data.noDirectory, /No proposals directory is configured/);
  }
  const { isError, text } = await call(client, 'target.get-proposal', { id: COMPLETE });
  assert.equal(isError, true);
  assert.match(text, /^NotFoundError: Refine /);
  await startService(PROPOSALS);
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
  // Every tool that takes a snapshot, by its own schema.
  const { tools } = await client.listTools();
  const pinnable = tools.filter(tool => 'snapshot' in (tool.inputSchema.properties ?? {}));
  assert.equal(pinnable.length, 9);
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
  const ref = 'component:default/hub-selector';
  const args: Record<string, object> = {
    'target.get-dossier': { ref },
    'target.get-neighbourhood': { ref },
    'target.find-path': { from: ref, to: ref },
    'target.simulate-removal': { remove: [ref] },
    'target.get-proposal': { ref },
  };
  for (const { name } of pinnable) {
    const { document } = await answerOf(client, name, { ...args[name], snapshot: first.id });
    assert.equal(document.snapshot.id, first.id, name);
  }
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

// "One tool reads one route": the ten, each with the parameters of its route.
test('Parity on fixtures', async () => {
  const client = await connect(settings.tokens.agent);
  const cases: [string, string, string, string][] = [
    ['shared-database', 'resource:default/db', 'component:default/w', 'resource:default/db'],
    ['bridge', 'component:default/r3', 'component:default/l1', 'component:default/r3'],
    ['cycle', 'component:default/x', 'component:default/in', 'component:default/out'],
  ];
  for (const [fixture, ref, from, to] of cases) {
    await serveSnapshot(fixture);
    const seen = new Set<string>();
    const same = async (
      name: string,
      args: Record<string, unknown>,
      route: string,
      parameters?: Record<string, unknown>,
    ) => {
      seen.add(`target.${name}`);
      return sameAsRoute(client, `target.${name}`, args, `/api/v1/${route}`, parameters);
    };

    await same('get-snapshot', {}, 'snapshots');
    await same('list-targets', { sort: '-fan-in', limit: 5 }, 'targets');
    await same('get-neighbourhood', { ref, depth: 2, direction: 'both', limit: 100 }, 'graph/neighborhood');
    const joined = await same('find-path', { from, to }, 'graph/path');
    assert.equal(joined.document.data.found, true);
    const [edge] = joined.document.data.edgeIds;
    // Two limits: one that leaves everything, one that cuts.
    for (const listLimit of [100, 2]) {
      await same('get-coverage', { listLimit }, 'coverage', {});
      await same('get-dossier', { ref, listLimit }, 'dossier');
      for (const removal of [{ remove: [ref] }, { removeEdge: [edge] }]) {
        await same('simulate-removal', { ...removal, listLimit }, 'whatif', removal);
      }
      await same('list-proposals', { listLimit }, 'proposals', {});
      await same('list-results', { proposal: COMPLETE, listLimit }, 'results', { proposal: COMPLETE });
    }
    const draft = await same('get-proposal', { ref }, 'proposal');
    assert.deepEqual(draft.document, draft.whole);
    assert.match(draft.document.data.outcome, /^(draft|refusal)$/);
    const refused = await same('get-proposal', { edge }, 'proposal');
    assert.equal(refused.document.data.outcome, 'refusal');
    assert.deepEqual([...seen].sort(), TOOLS);
  }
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
      const { document, cut, whole } = await sameAsRoute(
        client,
        'target.get-neighbourhood',
        { ref, direction, depth: 2 },
        '/api/v1/graph/neighborhood',
        { ref, direction, depth: 2, limit: 100 },
      );
      assert.deepEqual(document, whole);
      assert.equal(document.data.truncatedBy.includes('limit'), false);
      assert.deepEqual(cut, []);
    }
    const { document, whole } = await sameAsRoute(client, 'target.find-path', { from, to }, '/api/v1/graph/path');
    assert.deepEqual(document, whole);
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

// "Budget of an answer". `answerOf` checks the size of each.
test('Largest hubs of a real catalog', async () => {
  await serveSnapshot('real-catalog');
  const client = await connect(settings.tokens.agent);
  const called = new Set<string>();
  const under = async (name: string, args: Record<string, unknown> = {}) => {
    called.add(name);
    return answerOf(client, name, args);
  };
  await under('target.get-snapshot');
  await under('target.get-coverage');
  await under('target.list-proposals');
  await under('target.list-results', { proposal: COMPLETE });

  const hubs = new Set<string>();
  for (const sort of ['-fan-in', '-fan-out', '-blast-radius', '-exposure']) {
    const { document } = await under('target.list-targets', { sort, limit: 25 });
    for (const { ref } of document.data.targets.slice(0, 3)) {
      hubs.add(ref);
    }
  }
  assert.ok(hubs.size >= 4);
  const [first] = hubs;
  for (const ref of hubs) {
    for (const listLimit of [10, 100]) {
      await under('target.get-dossier', { ref, listLimit });
      await under('target.simulate-removal', { remove: [ref], listLimit });
    }
    for (const direction of ['dependents', 'dependencies', 'both']) {
      await under('target.get-neighbourhood', { ref, direction, depth: 3 });
    }
    await under('target.find-path', { from: ref, to: first });
    await under('target.get-proposal', { ref });
  }
  assert.deepEqual([...called].sort(), TOOLS);
  await client.close();
});

// "Nothing cut silently".
test('Long list', async () => {
  await serveSnapshot('real-catalog');
  const client = await connect(settings.tokens.agent);
  const [{ ref }] = (await answerOf(client, 'target.list-targets', { sort: '-fan-in', limit: 1 }))
    .document.data.targets;
  const { document, cut, whole } = await sameAsRoute(
    client,
    'target.simulate-removal',
    { remove: [ref] },
    '/api/v1/whatif',
  );
  const { length } = whole.data.impact.direct;
  assert.ok(length > 10);
  assert.deepEqual(
    cut.find((one: any) => one.path === 'data.impact.direct'),
    {
      path: 'data.impact.direct',
      returned: document.data.impact.direct.length,
      total: length,
    },
  );
  await client.close();
});

// "Questions answered by a workflow": the ten of the change brief, §1, in one or two calls each.
test('The ten questions of the change brief', async () => {
  await serveSnapshot('real-catalog');
  const client = await connect(settings.tokens.agent);
  const ask = async (name: string, args: Record<string, unknown> = {}) =>
    (await answerOf(client, `target.${name}`, args)).document;

  // 1. Which targets have the largest blast radius?
  const largest = (await ask('list-targets', { sort: '-blast-radius' })).data.targets;
  assert.ok(largest[0].blastRadius.count >= largest[1].blastRadius.count);
  // 2. Why does this target carry the label "Potential SPOF"?
  const [spof] = (await ask('list-targets', { label: ['potential-spof'], limit: 1 })).data.targets;
  const dossier = await ask('get-dossier', { ref: spof.ref });
  assert.match(JSON.stringify(dossier.why), /potential-spof.*upper bound/);
  // 3. What does this entity require, and what requires it?
  for (const direction of ['dependencies', 'dependents']) {
    const { data } = await ask('get-neighbourhood', { ref: spof.ref, direction });
    assert.ok(Array.isArray(data.edges));
  }
  // 4. Which resources and APIs are shared across systems, domains or owners?
  const shared = await ask('list-targets', { label: ['shared-resource', 'shared-api'] });
  assert.ok(shared.data.matched > 0);
  assert.ok(shared.data.targets[0].sharing);
  // 5. What changes, structurally, if this entity or this dependency is removed?
  const removal = await ask('simulate-removal', { remove: [spof.ref] });
  assert.ok(removal.data.impact.count > 0);
  // 6. Which declared path connects two entities?
  const [dependent] = removal.data.impact.transitive;
  const joined = await ask('find-path', { from: dependent, to: spof.ref });
  assert.equal(joined.data.found, true);
  // 7. Which targets are transit points?
  const transit = await ask('list-targets', { label: ['transit-point'], sort: '-betweenness' });
  assert.ok(transit.data.matched > 0);
  // 8. Which targets deserve an investigation first? By one dimension at a time, never combined.
  const exposed = await ask('list-targets', { sort: '-exposure' });
  assert.ok(exposed.data.labelCounts);
  // 9. What experiment proposals exist, and what do they say?
  const [{ id }] = (await ask('list-proposals')).data.proposals;
  assert.ok((await ask('get-proposal', { id })).data.proposal.hypothesis.statement);
  // 10. What is missing before an experiment on this target could be prepared?
  const { data } = await ask('get-proposal', { ref: spof.ref });
  assert.ok(
    data.outcome === 'refusal'
      ? data.explanation
      : data.proposal.resolution.some(({ source }: any) => source === 'missing'),
  );
  await client.close();
});

// "Errors that say what to do": 88 components of `real-catalog` have the excluded type.
test('Component of an excluded type', async () => {
  await serveSnapshot('real-catalog');
  const client = await connect(settings.tokens.agent);
  const { analysis } = (await answerOf(client, 'target.get-snapshot')).document;
  assert.deepEqual(analysis.excludedTypes, ['library']);
  const { typeFilter } = ((await fromService('/api/v1/coverage')) as any).data;
  const [{ ref }] = typeFilter[0].entities;
  const other = 'component:default/component-0368';

  for (const [name, args, parameter] of [
    ['target.get-dossier', { ref }, 'ref'],
    ['target.get-proposal', { ref }, 'ref'],
    ['target.find-path', { from: ref, to: other }, 'from'],
    ['target.find-path', { from: other, to: ref }, 'to'],
  ] as const) {
    const { isError, text } = await call(client, name, args);
    assert.equal(isError, true);
    assert.ok(
      text.startsWith(`InputError: Refine the call: \`${parameter}\` names a component of an excluded type`),
      text,
    );
    assert.ok(!text.includes(ref), text);
  }

  // The two that take it, as the error says.
  const around = await answerOf(client, 'target.get-neighbourhood', { ref });
  assert.ok(around.document.data.nodes.some((node: any) => node.ref === ref || node.id === ref));
  const without = await answerOf(client, 'target.simulate-removal', { remove: [ref] });
  assert.ok(JSON.stringify(without.document.data.removed).includes(ref));

  const { isError, text } = await call(client, 'target.find-path', {
    from: 'system:default/system-0098',
    to: other,
  });
  assert.equal(isError, true);
  assert.match(text, /^InputError: Refine .*`from`/);
  await client.close();
});

test('Values longer than a request', async () => {
  const client = await connect(settings.tokens.agent);
  const removeEdge = Array.from(
    { length: 50 },
    (_, index) =>
      `component:default/${'x'.repeat(230)}${index} technical component:default/${'y'.repeat(200)}`,
  );
  const { isError, text } = await call(client, 'target.simulate-removal', { removeEdge });
  assert.equal(isError, true);
  assert.match(text, /^InputError: Refine the call: .*fewer values/);
  await client.close();
});

// "Nothing cut silently".
test('More unread files than the service lists', async () => {
  const directory = path.join(settings.work, 'proposals-many');
  fs.mkdirSync(directory);
  for (let index = 0; index < 3_000; index += 1) {
    fs.writeFileSync(path.join(directory, `f${String(index).padStart(4, '0')}.yaml`), 'x: 1\n');
  }
  await startService(directory);
  const client = await connect(settings.tokens.agent);
  const { document, cut } = await answerOf(client, 'target.list-proposals');
  assert.deepEqual(cut, [{ path: 'data.unread', returned: 10, atLeast: 2_001 }]);
  assert.match(document.data.unread.at(-1).reasons[0].message, /the 999 after it/);
  await startService(PROPOSALS);
  await client.close();
});
