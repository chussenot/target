import {
  registerMswTestHooks,
  renderInTestApp,
} from '@backstage/frontend-test-utils';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { HttpResponse } from 'msw';
import { setupServer } from 'msw/node';
import largePage1 from '../../__testUtils__/recorded/generated-large/targets-page-1.json';
import largePage2 from '../../__testUtils__/recorded/generated-large/targets-page-2.json';
import passThrough from '../../__testUtils__/recorded/library-pass-through/targets.json';
import cursorGone from '../../__testUtils__/recorded/problems/cursor-gone.json';
import noSnapshot from '../../__testUtils__/recorded/problems/no-snapshot.json';
import snapshotNotHeld from '../../__testUtils__/recorded/problems/snapshot-not-held.json';
import unauthorized from '../../__testUtils__/recorded/problems/unauthorized.json';
import sharedNoMatch from '../../__testUtils__/recorded/shared-database/targets-no-match.json';
import sharedResources from '../../__testUtils__/recorded/shared-database/targets-kind-resource.json';
import sharedDatabase from '../../__testUtils__/recorded/shared-database/targets.json';
import starByFanInAscending from '../../__testUtils__/recorded/star/targets-by-fan-in-ascending.json';
import starByFanIn from '../../__testUtils__/recorded/star/targets-by-fan-in.json';
import star from '../../__testUtils__/recorded/star/targets.json';
import { problem, replay, testApi, type Seen } from '../../__testUtils__/api';
import { explorerRouteRef, targetsRouteRef } from '../../routes';
import { TargetsView } from './TargetsView';

const render = (pageSize?: number) =>
  renderInTestApp(<TargetsView pageSize={pageSize} />, {
    apis: [testApi()],
    mountedRoutes: {
      '/target/targets': targetsRouteRef,
      '/target/explorer': explorerRouteRef,
    },
  });

/** The entity refs of the rows shown, top to bottom. */
const table = () => screen.getByRole('grid', { name: 'Data table' });
const shownRefs = () =>
  within(table())
    .getAllByRole('row')
    .slice(1)
    .map(row => within(row).getAllByRole('rowheader')[0].textContent ?? '')
    .map(text => text.match(/(component|resource|api):\S+$/)?.[0] ?? text);

const rowOf = (name: string) =>
  within(table())
    .getByRole('rowheader', { name: new RegExp(`^${name}`) })
    .closest('tr')!;

const params = (request: Seen) => Object.fromEntries(request.url.searchParams);

/** What the targets route was asked. */
const targetsRequests = (seen: Seen[]) =>
  seen.filter(request => request.url.pathname.endsWith('/targets'));

describe('TargetsView', () => {
  const server = setupServer();
  registerMswTestHooks(server);

  /** The answers of shared-database, by the filters asked for. */
  const sharedDatabaseService = (seen: Seen[] = []) => [
    replay(
      '/targets',
      url => {
        const kinds = url.searchParams.getAll('kind');
        const labels = url.searchParams.getAll('label');
        if (kinds.join() === 'api' && labels.join() === 'potential-spof') {
          return sharedNoMatch;
        }
        return kinds.join() === 'resource' ? sharedResources : sharedDatabase;
      },
      seen,
    ),
  ];

  const choose = async (facet: string, value: string) => {
    await userEvent.click(screen.getByRole('button', { name: new RegExp(`${facet}$`) }));
    // An option is its value and, in brackets, its count over the whole snapshot.
    await userEvent.click(
      await screen.findByRole('option', {
        name: new RegExp(`^${value} \\(\\d+\\)$`),
      }),
    );
    await userEvent.keyboard('{Escape}');
  };

  // Spec topology-visualization, "Targets table".
  describe('Targets table', () => {
    it('Table on the shared database fixture', async () => {
      server.use(...sharedDatabaseService());

      await render();

      const row = within(await waitFor(() => rowOf('db')));
      expect(row.getByText('resource')).toBeInTheDocument();
      expect(row.getByText('database')).toBeInTheDocument();
      // The system and the owner, in the short form of Backstage: `group:default/team-data`.
      expect(row.getByText('data')).toBeInTheDocument();
      expect(row.getByText('team-data')).toBeInTheDocument();
      expect(row.getByText('Potential SPOF')).toBeInTheDocument();
      expect(row.getByText('Shared resource')).toBeInTheDocument();
      // Blast radius 5, exposure 0, fan-in 4, fan-out 0, depth 2 above and 0 below,
      // betweenness 0, 4 dependent systems and 4 dependent owners: the values of the API.
      expect(
        row.getAllByRole('gridcell').slice(-9).map(cell => cell.textContent),
      ).toEqual(['5', '0', '4', '0', '2', '0', '0', '4', '4']);

      const headers = screen
        .getAllByRole('columnheader')
        .map(header => header.textContent ?? '');
      expect(headers).toEqual([
        'Name',
        'Kind',
        'System',
        'Owner',
        'Labels',
        'Blast radiusupper bound over declared dependencies',
        'Exposure',
        'Fan-in',
        'Fan-out',
        'Depth above',
        'Depth below',
        'Betweenness',
        'Dependent systems',
        'Dependent owners',
      ]);
      // No column holds a combined score.
      expect(headers.filter(header => /score|total|overall|rank/i.test(header))).toEqual([]);
    });

    it('Sorting is delegated to the API', async () => {
      const seen: Seen[] = [];
      server.use(
        replay(
          '/targets',
          url =>
            ({ '-fan-in': starByFanIn, 'fan-in': starByFanInAscending })[
              url.searchParams.get('sort') ?? ''
            ] ?? star,
          seen,
        ),
      );
      await render();
      await waitFor(() => rowOf('h'));

      await userEvent.click(screen.getByRole('columnheader', { name: 'Fan-in' }));

      await waitFor(() => expect(seen).toHaveLength(2));
      expect(params(seen[1])).toEqual({
        sort: '-fan-in',
        limit: '50',
        snapshot: star.snapshot.id,
      });
      await waitFor(() =>
        expect(screen.getByRole('columnheader', { name: 'Fan-in' })).toHaveAttribute(
          'aria-sort',
          'descending',
        ),
      );
      // The hub first, and every row where the API put it.
      expect(shownRefs()).toEqual(starByFanIn.data.targets.map(t => t.ref));
      expect(shownRefs()[0]).toBe('resource:default/h');

      // The other direction is asked of the API too: the rows are never re-ranked here.
      await userEvent.click(screen.getByRole('columnheader', { name: 'Fan-in' }));

      expect(params(seen[2]).sort).toBe('fan-in');
      await waitFor(() =>
        expect(shownRefs()).toEqual(starByFanInAscending.data.targets.map(t => t.ref)),
      );
      expect(shownRefs().at(-1)).toBe('resource:default/h');
    });

    it('Loading further rows', async () => {
      const seen: Seen[] = [];
      server.use(
        replay(
          '/targets',
          url => (url.searchParams.has('cursor') ? largePage2 : largePage1),
          seen,
        ),
      );
      await render(5);
      await waitFor(() => expect(shownRefs()).toHaveLength(5));
      expect(screen.getByTestId('target-targets-count')).toHaveTextContent(
        '5 of 9066 matching targets shown',
      );

      await userEvent.click(screen.getByRole('button', { name: 'Load more rows' }));

      await waitFor(() => expect(shownRefs()).toHaveLength(10));
      expect(params(seen[1])).toEqual({
        sort: '-blast-radius',
        limit: '5',
        cursor: largePage1.data.nextCursor,
        snapshot: largePage1.snapshot.id,
      });
      expect(shownRefs()).toEqual(
        [...largePage1.data.targets, ...largePage2.data.targets].map(t => t.ref),
      );
      expect(screen.getByTestId('target-targets-count')).toHaveTextContent(
        '10 of 9066 matching targets shown',
      );
    });

    // tgt-4.8: a betweenness of 0.0000291... was shown as 0.0000, a value that is not zero
    // written as zero. The table writes a share as the dossier panel does.
    it('never shows a share that is not zero as zero', async () => {
      server.use(replay('/targets', largePage1));
      await render(5);
      await waitFor(() => expect(shownRefs()).toHaveLength(5));

      const small = largePage1.data.targets.filter(
        target => target.betweenness.value > 0 && target.betweenness.value < 0.0001,
      );
      expect(small.length).toBeGreaterThan(0);
      expect(within(table()).queryAllByText('0.0000')).toEqual([]);
      const row = within(table())
        .getByText(small[0].ref)
        .closest('tr')!;
      expect(small[0].betweenness.value).toBe(0.0000291678723736);
      expect(within(row).getByText('2.92e-5')).toBeInTheDocument();
    });

    it('offers no further rows after the last page', async () => {
      server.use(...sharedDatabaseService());

      await render();

      await waitFor(() => rowOf('db'));
      expect(screen.queryByRole('button', { name: 'Load more rows' })).toBeNull();
      expect(screen.getByTestId('target-targets-count')).toHaveTextContent(
        '10 of 10 matching targets shown; the snapshot has 10.',
      );
    });

    it('makes the name of a target the way to its dossier, in the address of the view', async () => {
      server.use(...sharedDatabaseService());

      await render();

      const link = await screen.findByRole('link', { name: 'db' });
      const href = new URL(link.getAttribute('href')!, 'http://backstage.test');
      expect(href.pathname).toBe('/target/targets');
      expect(href.searchParams.get('ref')).toBe('resource:default/db');
      // No dossier is open, and none was asked for, before a target is selected.
      expect(screen.queryByTestId('target-dossier-panel')).toBeNull();
      expect(
        screen.getByRole('link', { name: 'Open the Topology Explorer' }),
      ).toHaveAttribute('href', '/target/explorer');
    });
  });

  // Spec topology-visualization, "Targets facets".
  describe('Targets facets', () => {
    it('Facet by kind', async () => {
      const seen: Seen[] = [];
      server.use(...sharedDatabaseService(seen));
      await render();
      const before = (await waitFor(() => rowOf('db'))).textContent;
      expect(shownRefs()).toHaveLength(10);

      await choose('Kind', 'Resource');

      await waitFor(() => expect(shownRefs()).toEqual(['resource:default/db']));
      expect(params(targetsRequests(seen)[1])).toEqual({
        sort: '-blast-radius',
        kind: 'resource',
        limit: '50',
        snapshot: sharedDatabase.snapshot.id,
      });
      expect(
        within(screen.getByRole('grid', { name: 'Active facets' })).getByText(
          'Kind: Resource',
        ),
      ).toBeInTheDocument();
      // The same values as before the facet.
      expect(rowOf('db').textContent).toBe(before);
      expect(screen.getByTestId('target-targets-count')).toHaveTextContent(
        '1 of 1 matching targets shown; the snapshot has 10.',
      );

      await userEvent.click(screen.getByRole('button', { name: 'Clear facets' }));

      await waitFor(() => expect(shownRefs()).toHaveLength(10));
      expect(params(targetsRequests(seen)[2])).toEqual({
        sort: '-blast-radius',
        limit: '50',
        snapshot: sharedDatabase.snapshot.id,
      });
      expect(screen.queryByText('Kind: Resource')).toBeNull();
    });

    it('Facet with no result', async () => {
      const seen: Seen[] = [];
      server.use(...sharedDatabaseService(seen));
      await render();
      await waitFor(() => rowOf('db'));

      await choose('Kind', 'API');
      await choose('Label', 'Potential SPOF');

      expect(await screen.findByTestId('target-targets-empty')).toHaveTextContent(
        'No target matches the active facets: Kind: API; Label: Potential SPOF.',
      );
      expect(params(targetsRequests(seen).at(-1)!)).toMatchObject({
        kind: 'api',
        label: 'potential-spof',
      });
      expect(screen.queryByRole('alert')).toBeNull();
      expect(screen.getByTestId('target-snapshot-id')).toHaveTextContent(
        sharedDatabase.snapshot.id,
      );
    });

    // Bead tgt-4.7: the values come with the targets answer, and nothing else is asked.
    it('offers the values and counts of the targets answer, and asks for nothing else', async () => {
      const seen: Seen[] = [];
      const refused = () => new Response(null, { status: 500 });
      server.use(
        ...sharedDatabaseService(seen),
        replay('/graph/overview', refused, seen),
        replay('/coverage', refused, seen),
      );
      await render();
      await waitFor(() => rowOf('db'));

      const optionsOf = async (facet: string) => {
        await userEvent.click(
          screen.getByRole('button', { name: new RegExp(`${facet}$`) }),
        );
        const names = (await screen.findAllByRole('option')).map(
          option => option.textContent,
        );
        await userEvent.keyboard('{Escape}');
        return names;
      };

      expect(await optionsOf('Kind')).toEqual([
        'API (1)',
        'Component (8)',
        'Resource (1)',
      ]);
      expect(await optionsOf('System')).toEqual([
        'system:default/data (1)',
        'system:default/orders (2)',
        'system:default/payments (1)',
        'system:default/shipping (1)',
        'system:default/storefront (1)',
      ]);
      expect(await optionsOf('Domain')).toEqual(['domain:default/retail (6)']);
      expect(await optionsOf('Owner')).toEqual([
        'group:default/team-data (1)',
        'group:default/team-extra (1)',
        'group:default/team-orders (2)',
        'group:default/team-payments (1)',
        'group:default/team-shipping (1)',
        'group:default/team-web (1)',
      ]);
      expect(await optionsOf('Label')).toEqual([
        'Potential SPOF (1)',
        'Shared resource (1)',
      ]);
      // What the counts are over is said in words.
      expect(screen.getByTestId('target-facets')).toHaveTextContent(
        'counts the targets of the whole snapshot that have it, whatever the other facets',
      );
      // One request, the targets: no coverage report and no overview.
      expect(seen.map(request => request.url.pathname.split('/v1')[1])).toEqual([
        '/targets',
      ]);
      expect(screen.queryByRole('alert')).toBeNull();
    });

    it('asks for an owner and a system as full entity refs', async () => {
      const seen: Seen[] = [];
      server.use(...sharedDatabaseService(seen));
      await render();
      await waitFor(() => rowOf('db'));

      await choose('Owner', 'group:default/team-orders');
      await choose('System', 'system:default/orders');

      await waitFor(() => expect(targetsRequests(seen)).toHaveLength(3));
      expect(params(targetsRequests(seen)[2])).toMatchObject({
        owner: 'group:default/team-orders',
        system: 'system:default/orders',
      });
      expect(
        screen.getByText('Owner: group:default/team-orders'),
      ).toBeInTheDocument();
    });
  });

  // Spec topology-visualization, "Wording rules visible in the interface".
  describe('wording', () => {
    it('Exclusions stated', async () => {
      server.use(
        replay('/targets', passThrough),
      );

      await render();

      const banner = await screen.findByTestId('target-snapshot');
      expect(banner).toHaveTextContent(passThrough.snapshot.id);
      expect(banner).toHaveTextContent(`ingested ${passThrough.snapshot.firstIngestedAt}`);
      expect(banner).toHaveTextContent(
        'Excluded from the dependency projection: library components (3).',
      );
    });

    it('writes "upper bound over declared dependencies" with the blast radius, and "Potential SPOF"', async () => {
      server.use(...sharedDatabaseService());

      await render();

      await waitFor(() => rowOf('db'));
      expect(
        screen.getByRole('columnheader', { name: /Blast radius/ }),
      ).toHaveTextContent('upper bound over declared dependencies');
      expect(screen.getByTestId('target-targets-count')).toHaveTextContent(
        'a blast radius is an upper bound over declared dependencies',
      );
      expect(within(rowOf('db')).getByText('Potential SPOF')).toBeInTheDocument();
      expect(document.body).not.toHaveTextContent(/(?<!Potential )SPOF/);
      expect(document.body).not.toHaveTextContent(/redundan|alternative path|fall-?back/i);
    });
  });

  // Spec topology-visualization, "API text never rendered as HTML".
  it('Markup in an entity title', async () => {
    const [first, ...rest] = sharedDatabase.data.targets;
    const markup = '<img src=x onerror=alert(1)>';
    server.use(
      replay('/targets', {
        ...sharedDatabase,
        data: {
          ...sharedDatabase.data,
          targets: [
            {
              ...first,
              title: markup,
              owner: markup,
              labels: [{ ...first.labels[0], displayText: markup }],
            },
            ...rest,
          ],
        },
      }),
    );

    const { container } = await render();

    await waitFor(() => expect(screen.getAllByText(markup)).toHaveLength(3));
    expect(container.querySelector('img')).toBeNull();
  });

  // Spec topology-visualization, "One snapshot per view".
  describe('One snapshot per view', () => {
    it('Snapshot no longer held', async () => {
      const seen: Seen[] = [];
      let refreshed = false;
      server.use(
        replay(
          '/targets',
          url => {
            if (url.searchParams.has('cursor')) {
              refreshed = true;
              return problem(cursorGone);
            }
            if (url.searchParams.has('snapshot')) {
              return refreshed ? problem(snapshotNotHeld) : largePage1;
            }
            return refreshed ? passThrough : largePage1;
          },
          seen,
        ),
      );
      await render(5);
      await waitFor(() => expect(shownRefs()).toHaveLength(5));
      expect(screen.getByText('resource:default/db-00001')).toBeInTheDocument();

      await userEvent.click(screen.getByRole('button', { name: 'Load more rows' }));

      const alert = await screen.findByRole('alert');
      expect(alert).toHaveTextContent('The data was refreshed');
      // The rows of the snapshot that is gone are not kept beside the notice.
      expect(screen.queryByRole('grid', { name: 'Data table' })).toBeNull();
      expect(screen.queryByText('resource:default/db-00001')).toBeNull();

      await userEvent.click(
        screen.getByRole('button', { name: 'Reload on the current snapshot' }),
      );

      await waitFor(() =>
        expect(shownRefs()).toEqual(passThrough.data.targets.map(t => t.ref)),
      );
      expect(screen.getByTestId('target-snapshot-id')).toHaveTextContent(
        passThrough.snapshot.id,
      );
      const reload = targetsRequests(seen).at(-1)!;
      expect(params(reload)).toEqual({ sort: '-blast-radius', limit: '5' });
    });

    it('says the data was refreshed when a new order is asked of a snapshot that is gone', async () => {
      server.use(
        replay('/targets', url =>
          url.searchParams.has('snapshot') ? problem(snapshotNotHeld) : star,
        ),
      );
      await render();
      await waitFor(() => rowOf('h'));

      await userEvent.click(screen.getByRole('columnheader', { name: 'Exposure' }));

      expect(await screen.findByRole('alert')).toHaveTextContent(
        'The data was refreshed',
      );
      expect(screen.queryByRole('grid', { name: 'Data table' })).toBeNull();
    });
  });

  // Spec topology-visualization, "Behaviour when the API is unavailable or unauthorized".
  describe('when the API is unavailable or unauthorized', () => {
    it('Service down', async () => {
      server.use(replay('/targets', () => HttpResponse.error()));

      await render();

      expect(await screen.findByRole('alert')).toHaveTextContent(
        'TARGET is unavailable',
      );
      expect(screen.getByRole('button', { name: 'Retry' })).toBeInTheDocument();
      expect(screen.queryByRole('grid', { name: 'Data table' })).toBeNull();
      expect(screen.getByTestId('target-targets-view')).toBeInTheDocument();
    });

    it('says TARGET is unavailable while no snapshot is loaded yet', async () => {
      server.use(replay('/targets', () => problem(noSnapshot)));

      await render();

      const alert = await screen.findByRole('alert');
      expect(alert).toHaveTextContent('TARGET is unavailable');
      expect(alert).toHaveTextContent('No snapshot is loaded yet');
      expect(screen.queryByRole('grid', { name: 'Data table' })).toBeNull();
    });

    it('says access was refused for a 401', async () => {
      server.use(replay('/targets', () => problem(unauthorized)));

      await render();

      expect(await screen.findByRole('alert')).toHaveTextContent('Access was refused');
      expect(screen.queryByRole('grid', { name: 'Data table' })).toBeNull();
    });

    it('Retry succeeds', async () => {
      let up = false;
      server.use(
        replay('/targets', () => (up ? sharedDatabase : HttpResponse.error())),
      );
      await render();
      await screen.findByRole('alert');

      up = true;
      await userEvent.click(screen.getByRole('button', { name: 'Retry' }));

      await waitFor(() => rowOf('db'));
      expect(screen.queryByRole('alert')).toBeNull();
    });
  });
});
