import {
  actionsRegistryServiceFactory,
  actionsServiceFactory,
} from '@backstage/backend-defaults/alpha';
import {
  mockCredentials,
  mockServices,
  startTestBackend,
} from '@backstage/backend-test-utils';
import mcpPlugin from '@backstage/plugin-mcp-actions-backend';
import {
  allowRealFetch,
  startService,
  type Service,
} from './__testUtils__/service';
import targetPlugin from './index';

// The text an MCP client receives, through the real MCP Actions backend and the real registry.
// The requests are written by hand: the client of the MCP SDK is in `mcp-test/`.
describe('over MCP', () => {
  let service: Service;
  let backend: Awaited<ReturnType<typeof startTestBackend>>;

  beforeAll(async () => {
    allowRealFetch();
    service = await startService();
    backend = await startTestBackend({
      features: [
        targetPlugin,
        mcpPlugin,
        actionsRegistryServiceFactory,
        actionsServiceFactory,
        mockServices.rootConfig.factory({
          data: {
            backend: { actions: { pluginSources: ['target'] } },
            target: { baseUrl: service.baseUrl, token: 'service-token' },
          },
        }),
      ],
    });
  });
  afterAll(async () => {
    await backend?.stop();
    await service?.close();
  });

  async function request(method: string, params: object) {
    const response = await fetch(
      `http://127.0.0.1:${backend.server.port()}/api/mcp-actions/v1`,
      {
        method: 'POST',
        headers: {
          authorization: mockCredentials.user.header(),
          'content-type': 'application/json',
          accept: 'application/json, text/event-stream',
        },
        body: JSON.stringify({ jsonrpc: '2.0', id: 1, method, params }),
      },
    );
    const body = await response.text();
    return JSON.parse(body.replace(/^[^]*?data: /, '')).result;
  }

  // Spec "Strict parameters".
  it('Invalid values: the client reads the name of the unknown parameter', async () => {
    const { isError, content } = await request('tools/call', {
      name: 'target.get-snapshot',
      arguments: { limits: 3 },
    });

    expect(isError).toBe(true);
    expect(content[0].text).toMatch(/^InputError: /);
    expect(content[0].text).toContain(
      'Refine the call: `get-snapshot` does not take `limits`. Its parameters: `snapshot`.',
    );
    expect(service.seen).toHaveLength(0);
  });

  it('gives a client the parameters as a strict object', async () => {
    const { tools } = await request('tools/list', {});

    expect(tools[0].inputSchema).toMatchObject({
      type: 'object',
      additionalProperties: false,
      properties: { snapshot: { type: 'string' } },
    });
  });
});
