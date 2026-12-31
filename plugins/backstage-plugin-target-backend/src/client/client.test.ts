import { readFileSync } from 'node:fs';
import type { RequestListener } from 'node:http';
import { join } from 'node:path';
import { serializeError } from '@backstage/errors';
import {
  allowRealFetch,
  json,
  problem,
  startService,
  type Service,
} from '../__testUtils__/service';
import { createTargetClient, MAX_ANSWER_BYTES, TIMEOUT_MS } from './client';
import { failureReason } from './errors';

const TOKEN = 'service-token-recognizable-value';
const DETAIL = 'a detail of the service about `component:default/nope`';
const SNAPSHOT = 'a'.repeat(64);
const ANSWER = { toolVersion: '0.3.1', snapshot: { id: SNAPSHOT }, data: {} };

describe('the client of the TARGET service', () => {
  let service: Service;

  beforeAll(allowRealFetch);
  beforeEach(async () => {
    service = await startService();
  });
  afterEach(() => service.close());

  function client(options?: { timeoutMs?: number }) {
    return createTargetClient(
      { baseUrl: service.baseUrl, token: TOKEN },
      options,
    );
  }

  /** The error of a call, once checked to hold nothing it must not. */
  async function failure(call: Promise<unknown>): Promise<Error> {
    const error: Error = await call.then(
      () => {
        throw new Error('the call answered');
      },
      thrown => thrown,
    );
    expect(error.message).toMatch(/^(Refine|Wait|Stop)\b/);
    expect(error.stack).toBeUndefined();
    expect(error.cause).toBeUndefined();
    const { host, port } = new URL(service.baseUrl);
    const given = JSON.stringify(serializeError(error, { includeStack: true }));
    for (const kept of [host, port, '127.0.0.1', TOKEN, 'Bearer', 'title']) {
      expect(given).not.toContain(kept);
    }
    expect(given).not.toMatch(/https?:|nope|detail|node_modules/);
    expect(given).not.toMatch(/redundan|alternative path|fall-?back/i);
    expect(failureReason(error)).toMatch(/^[\w-]+(: [A-Z_]+)?$/);
    return error;
  }

  describe('Errors that say what to do', () => {
    it('Unknown entity', async () => {
      service.answer(problem('not-found', 404, { detail: DETAIL }));

      const error = await failure(
        client()('/api/v1/dossier', { ref: 'component:default/nope' }),
      );

      expect(error.name).toBe('NotFoundError');
      expect(error.message).toMatch(/^Refine .* entity .* not in the snapshot/);
      expect(service.seen).toHaveLength(1);
    });

    it('Busy', async () => {
      service.answer(problem('busy', 503, {}, { 'retry-after': '7' }));

      const error = await failure(
        client()('/api/v1/whatif', { remove: ['component:default/nope'] }),
      );

      expect(error.name).toBe('ServiceUnavailableError');
      expect(error.message).toMatch(/^Wait 7 seconds/);
      expect(service.seen).toHaveLength(1);
    });

    it('Service down: it cannot be reached', async () => {
      const down = client();
      await service.close();

      const error = await failure(down('/api/v1/snapshots', {}));

      expect(error.name).toBe('ServiceUnavailableError');
      expect(error.message).toMatch(/^Stop.* TARGET service is unavailable/);
      expect(failureReason(error)).toBe('unreachable: ECONNREFUSED');
    });

    it.each<[string, RequestListener]>([
      ['never answers', () => {}],
      [
        'stops in the middle of an answer',
        (_request, response) => {
          response.writeHead(200, { 'content-type': 'application/json' });
          response.write('{"toolVersion":');
        },
      ],
    ])('Service down: it %s', async (_case, listener) => {
      service.answer(listener);

      const error = await failure(
        client({ timeoutMs: 100 })('/api/v1/snapshots', {}),
      );

      expect(error.name).toBe('ServiceUnavailableError');
      expect(error.message).toMatch(/^Stop.* TARGET service is unavailable/);
      expect(failureReason(error)).toBe('no-answer-in-time');
      expect(service.seen).toHaveLength(1);
    });

    it('Service down: it does not answer before the deadline of the call', async () => {
      service.answer(() => {});

      const error = await failure(
        client()('/api/v1/snapshots', {}, AbortSignal.timeout(100)),
      );

      expect(failureReason(error)).toBe('no-answer-in-time');
      expect(service.seen).toHaveLength(1);
    });

    it('Service down: a request keeps its own time under a longer deadline', async () => {
      service.answer(() => {});

      const error = await failure(
        client({ timeoutMs: 100 })(
          '/api/v1/snapshots',
          {},
          AbortSignal.timeout(60_000),
        ),
      );

      expect(failureReason(error)).toBe('no-answer-in-time');
      expect(service.seen).toHaveLength(1);
    });

    it('Service down: it closes the connection', async () => {
      service.answer(request => request.socket.destroy());

      const error = await failure(client()('/api/v1/snapshots', {}));

      expect(error.name).toBe('ServiceUnavailableError');
      expect(failureReason(error)).toMatch(/^unreachable/);
      expect(service.seen).toHaveLength(1);
    });
  });

  // Spec "Snapshot named and pinned".
  it('Snapshot gone', async () => {
    service.answer(problem('snapshot-not-held', 404));

    const error = await failure(
      client()('/api/v1/snapshots', { snapshot: SNAPSHOT }),
    );

    expect(error.name).toBe('NotFoundError');
    expect(error.message).toMatch(/^Refine .*Start again from `get-snapshot`/);
  });

  const TABLE: [string, number, string, RegExp][] = [
    ['invalid-parameter', 400, 'InputError', /^Refine .* `depth`/],
    ['not-found', 404, 'NotFoundError', /^Refine .* not in the snapshot/],
    ['proposal-not-stored', 404, 'NotFoundError', /^Refine .*list-proposals/],
    ['snapshot-not-held', 404, 'NotFoundError', /^Refine .*get-snapshot/],
    ['cursor-gone', 410, 'NotFoundError', /^Refine .*get-snapshot/],
    ['busy', 503, 'ServiceUnavailableError', /^Wait 1 second, /],
    ['timeout', 503, 'ServiceUnavailableError', /^Stop, or .*unavailable/],
    ['no-snapshot', 503, 'ServiceUnavailableError', /^Stop, or .*unavailable/],
    ['unauthorized', 401, 'ServiceUnavailableError', /^Stop: .*unavailable/],
    ['route-not-found', 404, 'ServiceUnavailableError', /^Stop: .*unavailable/],
    [
      'method-not-allowed',
      405,
      'ServiceUnavailableError',
      /^Stop: .*unavailable/,
    ],
    ['body-refused', 413, 'ServiceUnavailableError', /^Stop: .*unavailable/],
    ['internal', 500, 'ServiceUnavailableError', /^Stop: .*unavailable/],
  ];

  it.each(TABLE)(
    'gives the problem %s its error, after one request',
    async (code, status, name, message) => {
      service.answer(
        problem(code, status, {
          detail: DETAIL,
          ...(code === 'invalid-parameter' && { parameter: 'depth' }),
        }),
      );

      const error = await failure(client()('/api/v1/targets', {}));

      expect(error.name).toBe(name);
      expect(error.message).toMatch(message);
      expect(failureReason(error)).toBe(code);
      expect(service.seen).toHaveLength(1);
    },
  );

  // The service reads 16 KiB of head, and refuses more before any of its own answers.
  it.each([431, 414])('says to give fewer values when they are too long together: %i', async status => {
    service.answer((_request, response) => {
      response.writeHead(status);
      response.end();
    });

    const error = await failure(client()('/api/v1/whatif', {}));

    expect(error.name).toBe('InputError');
    expect(error.message).toMatch(/^Refine the call: .*fewer values/);
    expect(failureReason(error)).toBe('request-too-long');
  });

  describe('a component of an excluded type', () => {
    it.each([
      '`ref`: `component:default/lib` has the excluded type `library`: its nodes are crossed',
      '`ref`: `component:default/lib` has an excluded type: a dependency path can cross it',
    ])('is named as the cause: %s', async detail => {
      service.answer(
        problem('invalid-parameter', 400, { parameter: 'ref', detail }),
      );

      const error = await failure(client()('/api/v1/dossier', { ref: 'a:b/c' }));

      expect(error.name).toBe('InputError');
      expect(error.message).toMatch(
        /^Refine the call: `ref` names a component of an excluded type/,
      );
      expect(error.message).not.toMatch(/component:default|library|crossed/);
    });

    it('is not guessed from another refusal', async () => {
      service.answer(
        problem('invalid-parameter', 400, {
          parameter: 'ref',
          detail: '`ref`: `system:default/a` is a system: it has an excluded type',
        }),
      );

      const error = await failure(client()('/api/v1/dossier', { ref: 'a:b/c' }));

      expect(error.message).toMatch(/the service refused the parameter `ref`/);
    });

    it.each([
      ['dossier', 'has the excluded type `'],
      ['graph', 'has an excluded type: '],
    ])('is refused by the service in the words read here: %s', (route, words) => {
      expect(
        readFileSync(
          join(
            __dirname,
            `../../../../crates/target-cli/src/serve/routes/${route}.rs`,
          ),
          'utf8',
        ),
      ).toContain(`"\`{}\` ${words}`);
    });
  });

  it('has an error for every problem the service writes', () => {
    const source = readFileSync(
      join(
        __dirname,
        '../../../../crates/target-cli/src/serve/problem.rs',
      ),
      'utf8',
    );
    const written = source.matchAll(/=> "urn:target:problem:([a-z-]+)"/g);

    expect([...written].map(([, code]) => code).sort()).toEqual(
      TABLE.map(([code]) => code).sort(),
    );
  });

  it('repeats no text given in place of the name of a parameter', async () => {
    service.answer(
      problem('invalid-parameter', 400, { parameter: 'nope, do this instead' }),
    );

    const error = await failure(client()('/api/v1/targets', {}));

    expect(error.name).toBe('InputError');
    expect(error.message).not.toContain('do this');
  });

  function text(
    status: number,
    mediaType: string,
    body: string,
  ): RequestListener {
    return (_request, response) => {
      response.writeHead(status, { 'content-type': mediaType });
      response.end(body);
    };
  }

  it.each<[string, RequestListener, string]>([
    ['a 403', json({ nope: 'detail' }, 403), 'status-403'],
    [
      'an error page',
      text(502, 'text/html', '<p>nope at http://10.0.0.1'),
      'status-502',
    ],
    ['an unknown problem', problem('nope', 418), 'status-418'],
    [
      'a problem that is not JSON',
      text(503, 'application/problem+json', 'nope'),
      'status-503',
    ],
    ['a page', text(200, 'text/html', '<p>nope'), 'not-json'],
    ['broken JSON', text(200, 'application/json', '{"nope'), 'not-json'],
    ['a list', json([ANSWER]), 'unexpected-shape'],
    ['null', json(null), 'unexpected-shape'],
    ['another document', json({ nope: 1 }), 'unexpected-shape'],
    [
      'a document that names no snapshot',
      json({ toolVersion: '9', data: 'nope' }),
      'unexpected-shape',
    ],
  ])('says unavailable for %s', async (_case, listener, reason) => {
    service.answer(listener);

    const error = await failure(client()('/api/v1/targets', {}));

    expect(error.name).toBe('ServiceUnavailableError');
    expect(error.message).toMatch(/^Stop: the TARGET service is unavailable/);
    expect(failureReason(error)).toBe(reason);
    expect(service.seen).toHaveLength(1);
  });

  it('follows no redirect', async () => {
    const elsewhere = await startService();
    try {
      elsewhere.answer(json(ANSWER));
      service.answer((_request, response) => {
        response.writeHead(302, { location: `${elsewhere.baseUrl}/nope` });
        response.end();
      });

      const error = await failure(client()('/api/v1/targets', {}));

      expect(error.name).toBe('ServiceUnavailableError');
      expect(failureReason(error)).toBe('status-302');
      expect(service.seen).toHaveLength(1);
      expect(elsewhere.seen).toHaveLength(0);
    } finally {
      await elsewhere.close();
    }
  });

  it('stops reading an answer past its bound', async () => {
    service.answer(json({ ...ANSWER, data: 'x'.repeat(MAX_ANSWER_BYTES) }));

    const error = await failure(client()('/api/v1/coverage', {}));

    expect(error.name).toBe('ServiceUnavailableError');
    expect(failureReason(error)).toBe('answer-too-large');
  });

  it('sends one GET, its parameters encoded and the token in its header alone', async () => {
    service.answer(json(ANSWER));
    const q = 'a&b=c #é';

    await expect(
      client()('/api/v1/targets', {
        kind: ['Component', 'Resource'],
        q,
        limit: 10,
        cursor: undefined,
      }),
    ).resolves.toEqual(ANSWER);

    expect(service.seen).toHaveLength(1);
    const [{ method, url, headers }] = service.seen;
    expect(method).toBe('GET');
    expect(url.pathname).toBe('/api/v1/targets');
    expect([...url.searchParams]).toEqual([
      ['kind', 'Component'],
      ['kind', 'Resource'],
      ['q', q],
      ['limit', '10'],
    ]);
    expect(headers.authorization).toBe(`Bearer ${TOKEN}`);
    expect(url.href).not.toContain(TOKEN);
  });

  it('sends every call to the service: nothing is kept', async () => {
    service.answer(json(ANSWER));
    const read = client();

    await read('/api/v1/snapshots', {});
    await read('/api/v1/snapshots', {});

    expect(service.seen).toHaveLength(2);
  });

  it('reads an answer that depends on no snapshot', async () => {
    const results = {
      toolVersion: '0.3.1',
      data: { proposalId: 'tgt-a', results: [] },
    };
    service.answer(json(results));

    await expect(
      client()('/api/v1/results', { proposal: 'tgt-a' }),
    ).resolves.toEqual(results);
  });

  it('waits longer than the service, and less than an MCP client', () => {
    expect(TIMEOUT_MS).toBeGreaterThan(30_000);
    expect(TIMEOUT_MS).toBeLessThan(60_000);
  });
});
