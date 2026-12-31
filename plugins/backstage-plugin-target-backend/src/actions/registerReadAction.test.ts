import {
  mockCredentials,
  mockServices,
} from '@backstage/backend-test-utils';
import { actionsRegistryServiceMock } from '@backstage/backend-test-utils/alpha';
import { AuthorizeResult } from '@backstage/plugin-permission-common';
import { registerReadAction } from './registerReadAction';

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
        parameters: z => z.object({ filter: z.string(), keep: z.number() }),
        route: '/api/v1/targets',
        query: ({ filter }) => ({ q: filter }),
        reduce: ({ snapshot }, { keep }) => ({ snapshot, keep }),
      },
    );
    const invoke = () =>
      registry.invoke({
        id: 'test:example',
        input: { filter: 'a private text', keep: 1 },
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

  it('asks the route its query, gives the reduced answer and logs no parameter', async () => {
    const { client, logger, invoke } = register(AuthorizeResult.ALLOW);

    await expect(invoke()).resolves.toEqual({
      output: { snapshot: ANSWER.snapshot, keep: 1 },
    });

    expect(client).toHaveBeenCalledWith('/api/v1/targets', {
      q: 'a private text',
    });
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
});
