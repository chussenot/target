import { spawn, type ChildProcess } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { Client } from '@modelcontextprotocol/sdk/client/index.js';
import { StreamableHTTPClientTransport } from '@modelcontextprotocol/sdk/client/streamableHttp.js';

function given(name: string): string {
  const value = process.env[name];
  if (!value) {
    throw new Error(`${name} is not set: run the test with \`mise run mcp-test\``);
  }
  return value;
}

/** What `scripts/mcp_test.sh` gives. */
export const settings = {
  work: given('MCP_WORK'),
  backendUrl: given('MCP_BACKEND_URL'),
  serviceAddress: given('MCP_SERVICE_ADDRESS'),
  targetBin: given('MCP_TARGET_BIN'),
  catalogBin: given('MCP_CATALOG_BIN'),
  tokens: {
    /** The token of the TARGET service. */
    api: given('TARGET_API_TOKEN'),
    catalog: given('TARGET_CATALOG_TOKEN'),
    /** Restricted to `mcp-actions` and `target`. */
    agent: given('TARGET_AGENT_TOKEN'),
    /** Restricted to `mcp-actions`. */
    mcpOnly: given('TARGET_MCP_ONLY_TOKEN'),
  },
};

const children: ChildProcess[] = [];

/** Starts a program with nothing of the environment of the run but `env`; its output goes to a log. */
function start(
  name: string,
  bin: string,
  args: string[],
  env: Record<string, string>,
): ChildProcess {
  const log = fs.openSync(path.join(settings.work, 'logs', `${name}.log`), 'a');
  const child = spawn(bin, args, { env, stdio: ['ignore', log, log] });
  fs.closeSync(log);
  children.push(child);
  return child;
}

async function stop(child: ChildProcess): Promise<void> {
  if (child.exitCode === null && child.signalCode === null) {
    const gone = new Promise(resolve => child.once('exit', resolve));
    child.kill('SIGKILL');
    await gone;
  }
}

export async function stopAll(): Promise<void> {
  await Promise.all(children.map(stop));
}

export async function until<T>(
  what: string,
  attempt: () => Promise<T | undefined>,
): Promise<T> {
  const deadline = Date.now() + 30_000;
  for (;;) {
    const value = await attempt().catch(() => undefined);
    if (value !== undefined) {
      return value;
    }
    if (Date.now() > deadline) {
      throw new Error(`not within 30 s: ${what}`);
    }
    await new Promise(resolve => setTimeout(resolve, 100));
  }
}

function logOf(name: string): string {
  return fs.readFileSync(path.join(settings.work, 'logs', `${name}.log`), 'utf8');
}

let catalog: ChildProcess | undefined;
let catalogs = 0;
/** The fixture the catalog serves. */
let current: string | undefined;
/** Port 0 asks for a free one; the catalogs after the first take the same. */
let catalogAddress = '127.0.0.1:0';

/** Serves the entities of a fixture as the catalog of the instance, in place of the one before. */
export async function serveCatalog(fixture: string): Promise<void> {
  if (catalog) {
    await stop(catalog);
  }
  catalogs += 1;
  current = fixture;
  const name = `catalog-${catalogs}`;
  catalog = start(
    name,
    settings.catalogBin,
    ['--listen', catalogAddress, '--entities', path.join(settings.work, 'catalogs', `${fixture}.yaml`)],
    { TARGET_CATALOG_TOKEN: settings.tokens.catalog },
  );
  catalogAddress = await until(`the catalog ${fixture} listens`, async () =>
    logOf(name).match(/ on http:\/\/(127\.0\.0\.1:\d+), /)?.[1],
  );
}

/** The same, unless it is served already, once the service answers from the snapshot of it. */
export async function serveSnapshot(fixture: string): Promise<void> {
  if (fixture === current) {
    return;
  }
  const served = async () =>
    ((await fromService('/api/v1/snapshots')) as { snapshot: { id: string } })
      .snapshot.id;
  const before = await served();
  await serveCatalog(fixture);
  await until(`the service serves ${fixture}`, async () =>
    (await served()) !== before || undefined,
  );
}

let service: ChildProcess | undefined;

/**
 * Starts `target serve` on the catalog, which it reads again twice a second, in place of the one
 * before. Without a directory of proposals, it has none.
 */
export async function startService(proposals?: string): Promise<void> {
  if (service) {
    await stop(service);
  }
  service = start(
    'serve',
    settings.targetBin,
    [
      'serve',
      '--listen',
      settings.serviceAddress,
      '--data-dir',
      path.join(settings.work, 'data'),
      '--catalog-url',
      `http://${catalogAddress}`,
      '--refresh-interval-ms',
      '500',
      ...(proposals ? ['--proposals-dir', proposals] : []),
    ],
    {
      TARGET_API_TOKEN: settings.tokens.api,
      TARGET_CATALOG_TOKEN: settings.tokens.catalog,
    },
  );
  await until('target serve serves a snapshot', async () =>
    (await fetch(`http://${settings.serviceAddress}/readyz`)).ok || undefined,
  );
}

/** How many requests the service has answered under `/api/`. */
export function requestsOfTheService(): number {
  return logOf('serve')
    .split('\n')
    .filter(line => line.startsWith('{'))
    .map(line => JSON.parse(line) as { message: string; route?: string })
    .filter(({ message, route }) => message === 'request' && route?.startsWith('/api/')).length;
}

/** A route with its parameters, a list repeated once per value. */
export function routeOf(route: string, parameters: Record<string, unknown> = {}): string {
  const query = new URLSearchParams();
  for (const [name, value] of Object.entries(parameters)) {
    for (const item of [value].flat()) {
      query.append(name, String(item));
    }
  }
  return query.size ? `${route}?${query}` : route;
}

/** One answer of the service, read without Backstage. */
export async function fromService(route: string): Promise<unknown> {
  const response = await fetch(`http://${settings.serviceAddress}${route}`, {
    headers: { Authorization: `Bearer ${settings.tokens.api}` },
  });
  if (!response.ok) {
    throw new Error(`the service answered ${response.status} to ${route}`);
  }
  return response.json();
}

/** The token of a signed-in user of the instance: the guest of the test application. */
export async function signIn(): Promise<string> {
  const response = await fetch(`${settings.backendUrl}/api/auth/guest/refresh`, {
    headers: { 'X-Requested-With': 'XMLHttpRequest' },
  });
  const { backstageIdentity } = (await response.json()) as {
    backstageIdentity?: { token?: string };
  };
  if (!backstageIdentity?.token) {
    throw new Error(`the sign-in of the guest answered ${response.status} without a token`);
  }
  return backstageIdentity.token;
}

/** Connects a standard MCP client to the focused server `target`, as whoever holds the token. */
export async function connect(token?: string): Promise<Client> {
  const client = new Client({ name: 'target-mcp-test', version: '0' });
  await client.connect(
    new StreamableHTTPClientTransport(new URL(`${settings.backendUrl}/api/mcp-actions/v1/target`), {
      requestInit: { headers: token ? { Authorization: `Bearer ${token}` } : {} },
    }),
  );
  return client;
}

/** One call of a tool: its answer or, of an error, its text. */
export async function call(client: Client, name: string, args: Record<string, unknown> = {}) {
  const result = await client.callTool({ name, arguments: args });
  const [first] = result.content as { type: string; text: string }[];
  return {
    isError: result.isError === true,
    text: first.text,
    answer: result.structuredContent as Record<string, any> | undefined,
  };
}
