import coverage from '../__testUtils__/recorded/shared-database/coverage.json';
import { registerMswTestHooks } from '@backstage/frontend-test-utils';
import { http, HttpResponse } from 'msw';
import { setupServer } from 'msw/node';
import chainPath from '../__testUtils__/recorded/linear-chain/path-a-d.json';
import cursorGone from '../__testUtils__/recorded/problems/cursor-gone.json';
import noSnapshot from '../__testUtils__/recorded/problems/no-snapshot.json';
import notFound from '../__testUtils__/recorded/problems/not-found.json';
import snapshotNotHeld from '../__testUtils__/recorded/problems/snapshot-not-held.json';
import unauthorized from '../__testUtils__/recorded/problems/unauthorized.json';
import neighborhood from '../__testUtils__/recorded/shared-database/neighborhood-db.json';
import overview from '../__testUtils__/recorded/shared-database/overview.json';
import dossier from '../__testUtils__/recorded/shared-database/dossier-db.json';
import targets from '../__testUtils__/recorded/shared-database/targets.json';
import whatIf from '../__testUtils__/recorded/shared-database/whatif-db.json';
import storedPackage from '../__testUtils__/recorded/stored/package-complete.json';
import storedProposals from '../__testUtils__/recorded/stored/proposals-hub-selector.json';
import storedResults from '../__testUtils__/recorded/stored/results-complete.json';
import proposal from '../__testUtils__/recorded/workload-hints/proposal-hub-selector.json';
import {
  API_URL,
  PROXY_URL,
  problem,
  replay,
  testClient,
  type Seen,
} from '../__testUtils__/api';
import { TargetApiError } from './TargetApiError';

describe('TargetClient', () => {
  const server = setupServer();
  registerMswTestHooks(server);

  // Spec topology-visualization, "Calls through the Backstage proxy".
  it('Requests go through the proxy', async () => {
    const seen: Seen[] = [];
    const everything: Seen[] = [];
    server.use(
      http.all('*', ({ request }) => {
        everything.push({ method: request.method, url: new URL(request.url) });
      }),
      replay('/targets', targets, seen),
      replay('/graph/overview', overview, seen),
      replay('/graph/neighborhood', neighborhood, seen),
      replay('/coverage', coverage, seen),
      replay(
        '/dossier',
        url =>
          url.searchParams.get('format') === 'md'
            ? new Response('# TARGET dossier', {
                headers: { 'content-type': 'text/markdown; charset=utf-8' },
              })
            : dossier,
        seen,
      ),
      replay('/whatif', whatIf, seen),
    );
    const client = testClient();

    await expect(client.listTargets()).resolves.toEqual(targets);
    await expect(client.getOverview()).resolves.toEqual(overview);
    await expect(client.getCoverage()).resolves.toEqual(coverage);
    await expect(
      client.getNeighborhood({ ref: 'resource:default/db' }),
    ).resolves.toEqual(neighborhood);

    await expect(
      client.getDossier({ ref: 'resource:default/db', snapshot: 'abc' }),
    ).resolves.toEqual(dossier);
    await expect(
      client.getDossierMarkdown({ ref: 'resource:default/db', snapshot: 'abc' }),
    ).resolves.toBe('# TARGET dossier');
    await expect(
      client.getWhatIf({
        remove: ['resource:default/db', 'component:default/o1'],
        removeEdge: ['component:default/o2 infrastructure resource:default/db'],
        snapshot: 'abc',
      }),
    ).resolves.toEqual(whatIf);
    // An entity ref and an edge id travel as query parameters, a list as a repeated one.
    expect(seen.slice(4).map(request => request.url.search)).toEqual([
      '?ref=resource%3Adefault%2Fdb&snapshot=abc',
      '?ref=resource%3Adefault%2Fdb&snapshot=abc&format=md',
      '?remove=resource%3Adefault%2Fdb&remove=component%3Adefault%2Fo1&removeEdge=component%3Adefault%2Fo2+infrastructure+resource%3Adefault%2Fdb&snapshot=abc',
    ]);

    expect(seen).toHaveLength(7);
    expect(everything).toHaveLength(7);
    for (const request of everything) {
      expect(request.method).toBe('GET');
      expect(request.url.href.startsWith(`${PROXY_URL}/target/`)).toBe(true);
    }
  });

  it('asks for the draft of one target, as JSON and as YAML, by GET', async () => {
    const seen: Seen[] = [];
    server.use(
      replay(
        '/proposal',
        url =>
          url.searchParams.get('format') === 'yaml'
            ? new Response('kind: ResilienceExperimentProposal\n', {
                headers: { 'content-type': 'application/yaml' },
              })
            : proposal,
        seen,
      ),
    );
    const request = {
      ref: 'component:default/hub-selector',
      label: 'potential-spof',
      snapshot: 'abc',
    } as const;

    await expect(
      testClient().getProposal({ ref: request.ref, snapshot: 'abc' }),
    ).resolves.toEqual(proposal);
    await expect(testClient().getProposalYaml(request)).resolves.toBe(
      'kind: ResilienceExperimentProposal\n',
    );

    expect(seen.map(({ method, url }) => [method, url.pathname, url.search])).toEqual([
      [
        'GET',
        '/api/proxy/target/api/v1/proposal',
        '?ref=component%3Adefault%2Fhub-selector&snapshot=abc',
      ],
      [
        'GET',
        '/api/proxy/target/api/v1/proposal',
        '?ref=component%3Adefault%2Fhub-selector&label=potential-spof&snapshot=abc&format=yaml',
      ],
    ]);
  });

  it('reads the stored proposals, one of them as YAML, its package and its results, by GET', async () => {
    const seen: Seen[] = [];
    const id = 'tgt-hub-selector-97126965a5';
    server.use(
      replay('/proposals', storedProposals, seen),
      replay(
        '/proposal',
        () =>
          new Response('kind: ResilienceExperimentProposal\n', {
            headers: { 'content-type': 'application/yaml' },
          }),
        seen,
      ),
      replay('/proposal/package', storedPackage, seen),
      replay('/results', storedResults, seen),
    );
    const client = testClient();

    await expect(
      client.listProposals({ ref: 'component:default/hub-selector', snapshot: 'abc' }),
    ).resolves.toEqual(storedProposals);
    await expect(client.getStoredProposalYaml({ id, snapshot: 'abc' })).resolves.toBe(
      'kind: ResilienceExperimentProposal\n',
    );
    await expect(client.getPackage({ id })).resolves.toEqual(storedPackage);
    await expect(client.listResults({ proposal: id })).resolves.toEqual(storedResults);

    expect(seen.map(({ method, url }) => `${method} ${url.pathname}${url.search}`)).toEqual([
      'GET /api/proxy/target/api/v1/proposals?ref=component%3Adefault%2Fhub-selector&snapshot=abc',
      `GET /api/proxy/target/api/v1/proposal?id=${id}&snapshot=abc&format=yaml`,
      `GET /api/proxy/target/api/v1/proposal/package?id=${id}`,
      `GET /api/proxy/target/api/v1/results?proposal=${id}`,
    ]);
  });

  it('asks for the declared dependency path from one entity to another, by GET', async () => {
    const seen: Seen[] = [];
    server.use(replay('/graph/path', chainPath, seen));

    await expect(
      testClient().getPath({
        from: 'component:default/a',
        to: 'component:default/d',
        snapshot: 'abc',
      }),
    ).resolves.toEqual(chainPath);

    expect(seen).toHaveLength(1);
    expect(seen[0].method).toBe('GET');
    expect(seen[0].url.pathname).toBe('/api/proxy/target/api/v1/graph/path');
    expect(seen[0].url.search).toBe(
      '?from=component%3Adefault%2Fa&to=component%3Adefault%2Fd&snapshot=abc',
    );
  });

  it('Proxy base URL is not assumed', async () => {
    const seen: string[] = [];
    server.use(
      http.get('*', ({ request }) => {
        seen.push(request.url);
        return HttpResponse.json(targets);
      }),
    );

    await testClient('https://portal.example.org/backstage').listTargets();

    expect(seen).toEqual([
      'https://portal.example.org/backstage/api/proxy/target/api/v1/targets',
    ]);
  });

  it('sends no credential of its own: the proxy adds the TARGET token', async () => {
    const headers: Headers[] = [];
    server.use(
      http.get(`${API_URL}/targets`, ({ request }) => {
        headers.push(request.headers);
        return HttpResponse.json(targets);
      }),
    );

    await testClient().listTargets();

    expect(headers).toHaveLength(1);
    expect(headers[0].get('authorization')).toBeNull();
    expect(headers[0].get('cookie')).toBeNull();
  });

  it('sends an entity ref as a query parameter and repeats a list parameter', async () => {
    const seen: Seen[] = [];
    server.use(
      replay('/targets', targets, seen),
      replay('/graph/neighborhood', neighborhood, seen),
    );
    const client = testClient();

    await client.listTargets({
      sort: '-fan-in',
      kind: ['resource', 'api'],
      owner: [],
      limit: 50,
      cursor: undefined,
    });
    await client.getNeighborhood({
      ref: 'resource:default/db',
      classes: ['technical', 'infrastructure'],
    });

    expect(seen[0].url.pathname).toBe('/api/proxy/target/api/v1/targets');
    expect(seen[0].url.search).toBe(
      '?sort=-fan-in&kind=resource&kind=api&limit=50',
    );
    expect(seen[1].url.pathname).toBe(
      '/api/proxy/target/api/v1/graph/neighborhood',
    );
    expect(seen[1].url.searchParams.get('ref')).toBe('resource:default/db');
    expect(seen[1].url.searchParams.getAll('classes')).toEqual([
      'technical',
      'infrastructure',
    ]);
  });

  describe('a refusal becomes a TargetApiError', () => {
    it.each([
      ['unauthorized', unauthorized, 'unauthorized'],
      ['a snapshot that is no longer held', snapshotNotHeld, 'stale'],
      ['a cursor that is gone', cursorGone, 'stale'],
      ['an unknown entity', notFound, 'not-found'],
      ['no snapshot yet', noSnapshot, 'unavailable'],
    ] as const)('%s', async (_name, document, kind) => {
      server.use(replay('/targets', () => problem(document)));

      const error = await testClient()
        .listTargets()
        .catch(e => e);

      expect(error).toBeInstanceOf(TargetApiError);
      expect(error.kind).toBe(kind);
      expect(error.status).toBe(document.status);
      expect(error.problemType).toBe(document.type);
      expect(error.title).toBe(document.title);
    });

    it('an invalid parameter keeps its detail', async () => {
      server.use(
        replay('/targets', () =>
          problem({
            type: 'urn:target:problem:invalid-parameter',
            title: 'A parameter is missing or invalid',
            status: 400,
            detail: '`limit`: at most 500',
            parameter: 'limit',
          }),
        ),
      );

      const error = await testClient()
        .listTargets()
        .catch(e => e);

      expect(error.kind).toBe('invalid');
      expect(error.detail).toBe('`limit`: at most 500');
    });

    it('the error page of the proxy is not read: no stack trace reaches a view', async () => {
      server.use(
        replay('/targets', () =>
          HttpResponse.json(
            {
              error: {
                name: 'AuthenticationError',
                message: 'Illegal token',
                stack: 'AuthenticationError: Illegal token\n    at verify (/app/auth.js:1:1)',
              },
              request: { method: 'GET', url: '/api/proxy/target/api/v1/targets' },
              response: { statusCode: 401 },
            },
            { status: 401 },
          ),
        ),
      );

      const error: TargetApiError = await testClient()
        .listTargets()
        .catch(e => e);

      expect(error.kind).toBe('unauthorized');
      expect(error.title).toBeUndefined();
      expect(error.detail).toBeUndefined();
      expect(JSON.stringify({ ...error, message: error.message })).not.toMatch(
        /Illegal token|auth\.js/,
      );
    });

    it('a service that cannot be reached is unavailable', async () => {
      server.use(replay('/targets', () => HttpResponse.error()));

      const error: TargetApiError = await testClient()
        .listTargets()
        .catch(e => e);

      expect(error).toBeInstanceOf(TargetApiError);
      expect(error.kind).toBe('unavailable');
      expect(error.status).toBeUndefined();
    });

    it('a gateway error of the proxy is unavailable', async () => {
      server.use(
        replay('/targets', () => new Response('Bad Gateway', { status: 502 })),
      );

      const error: TargetApiError = await testClient()
        .listTargets()
        .catch(e => e);

      expect(error.kind).toBe('unavailable');
      expect(error.status).toBe(502);
    });
  });
});
