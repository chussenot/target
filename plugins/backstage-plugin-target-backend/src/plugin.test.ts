import { actionsRegistryServiceFactory } from '@backstage/backend-defaults/alpha';
import {
  coreServices,
  createServiceFactory,
} from '@backstage/backend-plugin-api';
import {
  mockCredentials,
  mockServices,
  startTestBackend,
} from '@backstage/backend-test-utils';
import { AuthorizeResult } from '@backstage/plugin-permission-common';
import {
  allowRealFetch,
  json,
  problem,
  startService,
  type Service,
} from './__testUtils__/service';
import { acceptedBy } from './__testUtils__/tools';
import targetPlugin from './index';

const TOKEN = 'service-token-recognizable-value';
const SERVED = 'a'.repeat(64);
const OLDER = 'b'.repeat(64);
const ANSWER = {
  toolVersion: '0.3.1',
  snapshot: { id: SERVED, firstIngestedAt: '2026-12-31T05:10:41.044Z' },
  analysis: { excludedTypes: ['library'], excludedCounts: { library: 1 } },
  data: [{ id: SERVED, served: true, nodes: 6, edges: 5 }],
};

// The plugin with the real registry of Backstage, as the MCP Actions backend calls it: over the
// HTTP endpoint of the registry, with the credentials of a caller.
describe('the plugin target', () => {
  let service: Service;
  let stop: (() => Promise<unknown>) | undefined;
  let logger: ReturnType<typeof mockServices.logger.mock>;
  let actionsUrl: string;

  beforeAll(allowRealFetch);
  beforeEach(async () => {
    service = await startService();
    service.answer(json(ANSWER));
  });
  afterEach(async () => {
    await stop?.();
    stop = undefined;
    await service.close();
  });

  async function start(result: AuthorizeResult.ALLOW | AuthorizeResult.DENY) {
    logger = mockServices.logger.mock();
    const backend = await startTestBackend({
      features: [
        targetPlugin,
        actionsRegistryServiceFactory,
        mockServices.permissions.factory({ result }),
        createServiceFactory({
          service: coreServices.logger,
          deps: {},
          factory: () => logger,
        }),
        mockServices.rootConfig.factory({
          data: { target: { baseUrl: service.baseUrl, token: TOKEN } },
        }),
      ],
    });
    stop = () => backend.stop();
    // What a backend says while it starts is not a record of a call.
    jest.clearAllMocks();
    actionsUrl = `http://127.0.0.1:${backend.server.port()}/api/target/.backstage/actions/v1/actions`;
  }

  async function list(headers: Record<string, string>) {
    const response = await fetch(actionsUrl, { headers });
    return { status: response.status, body: await response.json() };
  }

  async function invoke(
    name: string,
    input: object,
    headers: Record<string, string> = {
      authorization: mockCredentials.user.header(),
    },
  ) {
    const response = await fetch(`${actionsUrl}/target:${name}/invoke`, {
      method: 'POST',
      headers: { 'content-type': 'application/json', ...headers },
      body: JSON.stringify(input),
    });
    return { status: response.status, body: await response.json() };
  }

  /** Every line the plugin logged since it started, whatever its level. */
  function logged() {
    return [logger.debug, logger.info, logger.warn, logger.error].flatMap(
      level => level.mock.calls,
    );
  }

  const user = { authorization: mockCredentials.user.header() };

  // Spec "Credentials required".
  it('Anonymous call', async () => {
    await start(AuthorizeResult.ALLOW);

    const { status } = await invoke('get-snapshot', {}, {
      authorization: mockCredentials.none.header(),
    });

    expect(status).toBe(401);
    expect(service.seen).toHaveLength(0);
  });

  // Spec "Read permission of a user".
  it('Denied user: none of the registered actions is listed or answers', async () => {
    // The actions come from the registry, so that a new one is here without a word.
    await start(AuthorizeResult.ALLOW);
    const names: string[] = (await list(user)).body.actions.map(
      ({ name }: { name: string }) => name,
    );
    expect(names).toHaveLength(10);
    for (const [index, name] of names.entries()) {
      await invoke(name, acceptedBy(name));
      // The same call, allowed, sends its request: what follows is the work of the permission.
      expect([name, service.seen.length]).toEqual([name, index + 1]);
    }
    await stop?.();
    service.seen.length = 0;

    await start(AuthorizeResult.DENY);

    expect((await list(user)).body.actions).toEqual([]);
    for (const name of names) {
      const { status, body } = await invoke(name, acceptedBy(name));
      expect([name, status, body.error.name]).toEqual([
        name,
        404,
        'NotFoundError',
      ]);
      expect(body.output).toBeUndefined();
    }
    expect(service.seen).toHaveLength(0);
  });

  it('Allowed user', async () => {
    await start(AuthorizeResult.ALLOW);

    const { status, body } = await invoke('get-snapshot', {});

    expect(status).toBe(200);
    expect(body.output).toEqual(ANSWER);
    expect(service.seen.map(({ url }) => url.pathname)).toEqual([
      '/api/v1/snapshots',
    ]);
    expect(service.seen[0].url.search).toBe('');
  });

  it('pins the snapshot the caller names', async () => {
    await start(AuthorizeResult.ALLOW);

    await invoke('get-snapshot', { snapshot: OLDER });

    expect(service.seen[0].url.searchParams.get('snapshot')).toBe(OLDER);
  });

  // Spec "Strict parameters".
  it.each([
    ['an unknown parameter', { limits: 3 }, 'limits'],
    ['a value of another form', { snapshot: 'latest' }, 'snapshot'],
    ['a value of another type', { snapshot: 7 }, 'snapshot'],
  ])('Invalid values: %s', async (_case, input, parameter) => {
    await start(AuthorizeResult.ALLOW);

    const { status, body } = await invoke('get-snapshot', input);

    expect(status).toBe(400);
    expect(body.error.name).toBe('InputError');
    expect(body.error.message).toContain(parameter);
    expect(body.error.message).toContain('Refine the call');
    expect(service.seen).toHaveLength(0);
  });

  it('Invalid values: the name of an unknown parameter, plain and bounded', async () => {
    await start(AuthorizeResult.ALLOW);
    const name = `a"\n<b>${'x'.repeat(500)}`;

    const { status, body } = await invoke('get-snapshot', {
      [name]: 1,
      second: 2,
      third: 3,
      fourth: 4,
    });

    expect(status).toBe(400);
    expect(body.error.message).toContain(
      `\`a???b?${'x'.repeat(34)}\`, \`second\`, \`third\` and 1 more`,
    );
    expect(body.error.message).not.toContain('x'.repeat(35));
    expect(body.error.message).not.toContain('<b>');
    expect(service.seen).toHaveLength(0);
  });

  // Spec "Errors that say what to do".
  it('Busy', async () => {
    await start(AuthorizeResult.ALLOW);
    service.answer(problem('busy', 503, {}, { 'retry-after': '7' }));

    const { status, body } = await invoke('simulate-removal', {
      remove: ['resource:default/db'],
    });

    expect(status).toBe(503);
    expect(body.error.name).toBe('ServiceUnavailableError');
    expect(body.error.message).toContain('Wait 7 seconds, then call again');
    expect(service.seen).toHaveLength(1);
  });

  // Spec "Each call is logged".
  it('Record of a call', async () => {
    await start(AuthorizeResult.ALLOW);
    service.answer(
      json({ ...ANSWER, data: { targets: [], nextCursor: undefined } }),
    );

    const { status } = await invoke('list-targets', { q: 'payroll' });

    expect(status).toBe(200);
    expect(service.seen[0].url.searchParams.get('q')).toBe('payroll');
    expect(JSON.stringify(logged())).not.toContain('payroll');
    expect(logged()).toEqual([
      [
        'TARGET action answered',
        {
          action: 'list-targets',
          principal: mockCredentials.user().principal.userEntityRef,
          snapshot: SERVED,
          durationMs: expect.any(Number),
        },
      ],
    ]);
  });

  it('Record of a call that failed', async () => {
    await start(AuthorizeResult.ALLOW);
    service.answer(problem('snapshot-not-held', 404));

    const { status, body } = await invoke('get-snapshot', { snapshot: OLDER });

    expect(status).toBe(404);
    expect(body.error.message).toContain('Start again from `get-snapshot`');
    expect(logged()).toEqual([
      [
        'TARGET action failed',
        {
          action: 'get-snapshot',
          principal: mockCredentials.user().principal.userEntityRef,
          snapshot: OLDER,
          durationMs: expect.any(Number),
          reason: 'snapshot-not-held',
        },
      ],
    ]);
  });

  it('names a service as its caller, and logs no token', async () => {
    await start(AuthorizeResult.ALLOW);

    await invoke('get-snapshot', {}, {
      authorization: mockCredentials.service.header(),
    });

    expect(logged()).toHaveLength(1);
    expect(logged()[0][1]).toMatchObject({
      principal: mockCredentials.service().principal.subject,
    });
    expect(JSON.stringify(logged())).not.toContain(TOKEN);
  });

  // Specs "Ten read-only tools" and "Descriptions carry the reading rules".
  it('lists read-only actions that say how to read them', async () => {
    await start(AuthorizeResult.ALLOW);

    const { actions } = (await list(user)).body;

    expect(actions.map(({ id }: { id: string }) => id)).toEqual([
      'target:get-snapshot',
      'target:get-coverage',
      'target:list-targets',
      'target:get-dossier',
      'target:get-neighbourhood',
      'target:find-path',
      'target:simulate-removal',
      'target:list-proposals',
      'target:get-proposal',
      'target:list-results',
    ]);
    for (const { description, attributes, schema } of actions) {
      expect(attributes).toEqual({
        readOnly: true,
        destructive: false,
        idempotent: true,
      });
      expect(description.length).toBeLessThanOrEqual(4_000);
      expect(schema.input.additionalProperties).toBe(false);
      for (const parameter of Object.values<{ description?: string }>(
        schema.input.properties,
      )) {
        expect(parameter.description).toBeTruthy();
      }
      const words = JSON.stringify([description, schema.input]);
      expect(words).not.toMatch(/\b(scor|sever|risk)/i);
      expect(words).not.toMatch(/redundan|alternative path|fall-?back|\bproves?\b/i);
      expect(words).not.toMatch(/(?<!Potential )SPOF/);
    }
  });
});
