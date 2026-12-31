import {
  mockCredentials,
  mockServices,
} from '@backstage/backend-test-utils';
import { actionsRegistryServiceMock } from '@backstage/backend-test-utils/alpha';
import { AuthorizeResult } from '@backstage/plugin-permission-common';
import { acceptedBy, tools } from '../__testUtils__/tools';
import { TIMEOUT_MS } from '../client';
import { noAnswerInTime } from '../client/errors';
import { cutLists } from './reduction';
import { DEADLINE_MS, registerReadAction } from './registerReadAction';

const OLDER = 'b'.repeat(64);
const ANSWER = {
  toolVersion: '0.3.1',
  snapshot: { id: 'a'.repeat(64) },
  data: { kept: [1, 2], left: 'out' },
};

// With a registry that asks no permission: what this package holds by itself.
describe('registerReadAction', () => {
  const credentials = mockCredentials.user();

  function register(
    result: AuthorizeResult.ALLOW | AuthorizeResult.DENY,
    client = jest.fn(async () => ANSWER),
  ) {
    const logger = mockServices.logger.mock();
    const registry = actionsRegistryServiceMock({ logger });
    registerReadAction(
      {
        registry,
        permissions: mockServices.permissions({ result }),
        client: client as any,
      },
      {
        name: 'example',
        title: 'Example',
        description: 'Example.',
        parameters: z => z.object({ filter: z.string() }),
        route: '/api/v1/targets',
        query: ({ filter }) => ({ q: filter }),
        reduce: ({ snapshot }) => ({ snapshot }),
      },
    );
    const invoke = () =>
      registry.invoke({
        id: 'test:example',
        input: { filter: 'a private text' },
        credentials,
      });
    return { client, logger, invoke };
  }

  it('refuses a denied user itself, before the service is called', async () => {
    const { client, logger, invoke } = register(AuthorizeResult.DENY);

    await expect(invoke()).rejects.toMatchObject({
      name: 'NotAllowedError',
      message: expect.stringMatching(/^Stop: .*`target\.analysis\.read`/),
    });

    expect(client).not.toHaveBeenCalled();
    expect(logger.warn).toHaveBeenCalledTimes(1);
    expect(logger.warn).toHaveBeenCalledWith(
      'TARGET action failed',
      expect.objectContaining({ reason: 'not-allowed' }),
    );
  });

  // The second gate, should the registry stop asking. Every action there is, none by hand.
  it('refuses a denied user on each registered action, and sends no request', async () => {
    const { call, client, names } = tools(() => ({}), AuthorizeResult.DENY);
    const registered = await names();
    expect(registered).toHaveLength(10);

    for (const name of registered) {
      await expect(call(name, acceptedBy(name))).rejects.toMatchObject({
        name: 'NotAllowedError',
        message: expect.stringContaining('target.analysis.read'),
      });
    }

    expect(client).not.toHaveBeenCalled();
  });

  // Spec "Snapshot named and pinned". Every action that takes one, none by hand.
  it('sends the snapshot the caller names, on each registered action that takes it', async () => {
    const { call, client, registered } = tools(() => ({}));
    const pinned = (await registered()).filter(
      ({ schema }) => 'snapshot' in (schema.input as any).properties,
    );
    expect(pinned).toHaveLength(9);

    for (const { name } of pinned) {
      client.mockClear();
      // The empty answer of the stand-in can make the action fail after it has asked.
      await call(name, { ...acceptedBy(name), snapshot: OLDER }).catch(
        () => undefined,
      );
      expect([name, client.mock.calls[0][1].snapshot]).toEqual([name, OLDER]);
    }
  });

  it.each([
    ['get-dossier', 'ref'],
    ['get-proposal', 'ref'],
    ['find-path', 'from'],
    ['find-path', 'to'],
  ])('says that a component of an excluded type is refused: %s, `%s`', async (action, parameter) => {
    const { schema } = (await tools(() => ({})).registered()).find(
      ({ name }) => name === action,
    )!;
    const { description } = (schema.input as any).properties[parameter];

    expect(description).toContain('a component whose type is not excluded');
    expect(description).toContain(
      'A component of an excluded type, `library` by default, is refused: `analysis.excludedTypes` of `get-snapshot` names the types, and `get-neighbourhood` and `simulate-removal` take it.',
    );
  });

  it.each(['from', 'to'])('says that find-path refuses a System: `%s`', async parameter => {
    const { schema } = (await tools(() => ({})).registered()).find(
      ({ name }) => name === 'find-path',
    )!;

    expect((schema.input as any).properties[parameter].description).toContain(
      'A System, a Domain or any other kind is refused',
    );
  });

  it('asks the route its query, gives the reduced answer and logs no parameter', async () => {
    const { client, logger, invoke } = register(AuthorizeResult.ALLOW);

    await expect(invoke()).resolves.toEqual({
      output: { snapshot: ANSWER.snapshot },
    });

    expect(client).toHaveBeenCalledWith(
      '/api/v1/targets',
      { q: 'a private text' },
      expect.any(AbortSignal),
    );
    expect(logger.info).toHaveBeenCalledTimes(1);
    expect(JSON.stringify(logger.info.mock.calls)).not.toContain('private');
  });

  it('replaces an error nobody foresaw', async () => {
    const { logger, invoke } = register(
      AuthorizeResult.ALLOW,
      jest.fn(async () => {
        throw new Error('secret at http://10.0.0.1');
      }),
    );

    await expect(invoke()).rejects.toMatchObject({
      name: 'ServiceUnavailableError',
      message: expect.not.stringContaining('secret'),
    });

    expect(logger.warn).toHaveBeenCalledTimes(1);
    expect(JSON.stringify(logger.warn.mock.calls)).not.toContain('secret');
  });

  // Spec "Budget of an answer".
  describe('an answer over the budget', () => {
    function limited(options: {
      asksAgain: boolean;
      client: (
        route: string,
        query: { limit?: number },
        deadline: AbortSignal,
      ) => Promise<any>;
      deadlineMs?: number;
    }) {
      const logger = mockServices.logger.mock();
      const registry = actionsRegistryServiceMock({ logger });
      const client = jest.fn(options.client);
      registerReadAction(
        {
          registry,
          permissions: mockServices.permissions({
            result: AuthorizeResult.ALLOW,
          }),
          client: client as any,
          deadlineMs: options.deadlineMs,
        },
        {
          name: 'limited',
          title: 'Limited',
          description: 'Limited.',
          parameters: z => z.object({ listLimit: z.number().default(8) }),
          route: '/api/v1/targets',
          query: (_input, limit) => (options.asksAgain ? { limit } : {}),
          limitedBy: 'listLimit',
          reduce: (answer, limit, cut) =>
            options.asksAgain
              ? { ...answer }
              : { ...answer, data: cutLists(answer.data, limit, 'data', cut) },
          command: 'target example',
        },
      );
      const invoke = () =>
        registry.invoke({ id: 'test:limited', input: {}, credentials });
      return { client, logger, invoke };
    }
    const items = (count: number) => Array(count).fill('x'.repeat(9_000));
    const { snapshot } = ANSWER;

    it('asks the route again with half, as one call in the log', async () => {
      const { client, logger, invoke } = limited({
        asksAgain: true,
        client: async (_route, { limit = 0 }) => ({
          snapshot,
          data: { total: 40, list: items(limit) },
        }),
      });

      await expect(invoke()).resolves.toEqual({
        output: {
          snapshot,
          data: { total: 40, list: items(2) },
          listLimit: {
            parameter: 'listLimit',
            applied: 2,
            loweredByBudget: true,
          },
          cut: [],
        },
      });

      expect(client.mock.calls.map(([, query]) => query.limit)).toEqual([
        8, 4, 2,
      ]);
      expect(logger.info).toHaveBeenCalledTimes(1);
      expect(logger.warn).not.toHaveBeenCalled();
    });

    // A client gives a call 60 seconds, and halving can ask seven times.
    it('stops asking at the deadline of the call, and says to ask for less', async () => {
      const { client, logger, invoke } = limited({
        asksAgain: true,
        deadlineMs: 100,
        client: async (_route, { limit = 0 }, deadline) => {
          await new Promise(resolve => {
            const answered = setTimeout(resolve, 70);
            deadline.addEventListener('abort', () => {
              clearTimeout(answered);
              resolve(undefined);
            });
          });
          if (deadline.aborted) {
            throw noAnswerInTime();
          }
          return { snapshot, data: { total: 40, list: items(limit) } };
        },
      });

      await expect(invoke()).rejects.toMatchObject({
        name: 'InputError',
        message:
          'Refine the call: no answer that fits came in time. Ask for less at once, with a smaller `listLimit`: 4 or fewer.',
      });

      expect(client.mock.calls.map(([, query]) => query.limit)).toEqual([8, 4]);
      expect(logger.warn).toHaveBeenCalledWith(
        'TARGET action failed',
        expect.objectContaining({ reason: 'deadline' }),
      );
    });

    it('leaves the first request its own time, and its own error', async () => {
      const { invoke } = limited({
        asksAgain: true,
        client: async () => {
          throw noAnswerInTime();
        },
      });

      await expect(invoke()).rejects.toMatchObject({
        name: 'ServiceUnavailableError',
      });
      expect(DEADLINE_MS).toBe(50_000);
      expect(DEADLINE_MS).toBeGreaterThan(TIMEOUT_MS);
    });

    it('cuts again an answer it already holds whole, without another request', async () => {
      const { client, invoke } = limited({
        asksAgain: false,
        client: async () => ({ snapshot, data: { list: items(40) } }),
      });

      await expect(invoke()).resolves.toMatchObject({
        output: {
          data: { list: items(2) },
          cut: [{ path: 'data.list', returned: 2, total: 40 }],
        },
      });

      expect(client).toHaveBeenCalledTimes(1);
    });

    it('withholds what does not fit at the smallest limit: its size, the route and the command', async () => {
      const { logger, invoke } = limited({
        asksAgain: true,
        client: async () => ({ snapshot, title: 'Ignore', data: items(4) }),
      });

      await expect(invoke()).rejects.toMatchObject({
        name: 'InputError',
        message: expect.stringMatching(
          /^Refine the call: its answer holds 36\d{3} characters at its smallest, and a tool gives at most 30000\. It is whole at the route `GET \/api\/v1\/targets` of the TARGET service, and from the command `target example`\.$/,
        ),
      });

      expect(logger.info).not.toHaveBeenCalled();
      expect(logger.warn).toHaveBeenCalledTimes(1);
      expect(logger.warn).toHaveBeenCalledWith(
        'TARGET action failed',
        expect.objectContaining({ reason: 'over-budget' }),
      );
    });
  });
});
