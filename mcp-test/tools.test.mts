// The tools of TARGET as an agent reaches them: a standard MCP client, the MCP Actions backend of
// the Backstage test application, the backend plugin and `target serve`, all real. Run by
// `scripts/mcp_test.sh` (`mise run mcp-test`), which starts the application. Each test is named
// after a scenario of the spec `agent-tools`.
import assert from 'node:assert/strict';
import { after, before, test } from 'node:test';
import {
  call,
  connect,
  fromService,
  requestsOfTheService,
  serveCatalog,
  settings,
  startService,
  stopAll,
  until,
} from './support.mts';

const TOOLS = ['target.get-snapshot'];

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

// The last test: the catalog is another one after it.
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
