import {
  registerMswTestHooks,
  renderInTestApp,
} from '@backstage/frontend-test-utils';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { ElementDefinition } from 'cytoscape';
import { setupServer } from 'msw/node';
import notFound from '../../__testUtils__/recorded/problems/not-found.json';
import snapshotNotHeld from '../../__testUtils__/recorded/problems/snapshot-not-held.json';
import unauthorized from '../../__testUtils__/recorded/problems/unauthorized.json';
import neighborhood from '../../__testUtils__/recorded/shared-database/neighborhood-db.json';
import overview from '../../__testUtils__/recorded/shared-database/overview.json';
import { problem, replay, testApi, type Seen } from '../../__testUtils__/api';
import { ExplorerView } from './ExplorerView';

// The canvas needs a browser: what the view hands to Cytoscape.js is what is checked here.
const drawn: ElementDefinition[][] = [];
jest.mock('../../components/GraphCanvas/cytoscape', () => ({
  loadCytoscape: () =>
    Promise.resolve((options: { elements: ElementDefinition[] }) => {
      drawn.push(options.elements);
      return { destroy: () => {} };
    }),
}));

const render = (search: string) =>
  renderInTestApp(<ExplorerView />, {
    apis: [testApi()],
    mountPath: '/target/explorer',
    initialRouteEntries: [`/target/explorer${search}`],
  });

describe('ExplorerView', () => {
  const server = setupServer();
  registerMswTestHooks(server);
  beforeEach(() => {
    drawn.length = 0;
  });

  // Spec topology-visualization, "Navigation entry and two views".
  it('Explorer has its own address', async () => {
    const seen: Seen[] = [];
    server.use(replay('/graph/neighborhood', neighborhood, seen));

    await render('?ref=resource%3Adefault%2Fdb');

    expect(await screen.findByTestId('target-explorer-centre')).toHaveTextContent(
      'Centred on db',
    );
    expect(seen).toHaveLength(1);
    expect(seen[0].method).toBe('GET');
    expect(seen[0].url.searchParams.get('ref')).toBe('resource:default/db');
    expect(seen[0].url.searchParams.has('snapshot')).toBe(false);
    await waitFor(() => expect(drawn).toHaveLength(1));
    expect(drawn[0].filter(e => e.group === 'nodes')).toHaveLength(5);
    expect(drawn[0].filter(e => e.group === 'edges')).toHaveLength(4);
    expect(drawn[0].find(e => e.classes === 'centre')?.data.id).toBe(
      'resource:default/db',
    );
  });

  it('asks for the snapshot its address names and says which snapshot it shows', async () => {
    const seen: Seen[] = [];
    server.use(replay('/graph/neighborhood', neighborhood, seen));

    await render(`?ref=resource%3Adefault%2Fdb&snapshot=${neighborhood.snapshot.id}`);

    expect(await screen.findByTestId('target-snapshot-id')).toHaveTextContent(
      neighborhood.snapshot.id,
    );
    expect(seen[0].url.searchParams.get('snapshot')).toBe(neighborhood.snapshot.id);
    expect(screen.getByTestId('target-excluded')).toHaveTextContent(
      'library components (1)',
    );
  });

  it('says that a truncated neighborhood is partial, and what the arrows mean', async () => {
    server.use(replay('/graph/neighborhood', neighborhood));

    await render('?ref=resource%3Adefault%2Fdb');

    expect(await screen.findByTestId('target-explorer-partial')).toHaveTextContent(
      'This neighborhood is partial',
    );
    expect(screen.getByTestId('target-explorer-partial')).toHaveTextContent(
      '4 of the entities drawn have neighbors that are not shown',
    );
    expect(screen.getByTestId('target-explorer-summary')).toHaveTextContent(
      '5 entities and 4 declared dependency edges, to depth 1.',
    );
    expect(
      screen.getByText(
        /an arrow goes from the entity that requires to the entity that is required/,
      ),
    ).toBeInTheDocument();
  });

  it('does not call a complete neighborhood partial', async () => {
    server.use(
      replay('/graph/neighborhood', {
        ...neighborhood,
        data: { ...neighborhood.data, truncated: false, truncatedBy: [] },
      }),
    );

    await render('?ref=resource%3Adefault%2Fdb');

    await screen.findByTestId('target-explorer-centre');
    expect(screen.queryByTestId('target-explorer-partial')).toBeNull();
  });

  // Spec topology-visualization, "Explorer entry by search or target".
  it('No entity chosen', async () => {
    const seen: Seen[] = [];
    server.use(
      replay('/graph/overview', overview, seen),
      replay('/graph/neighborhood', neighborhood, seen),
    );

    await render('');

    expect(await screen.findByTestId('target-explorer-empty')).toHaveTextContent(
      'No entity is chosen',
    );
    const systems = screen.getAllByRole('grid')[0];
    const row = within(systems).getByText('system:default/orders').closest('tr')!;
    expect(within(row).getByText('2')).toBeInTheDocument();
    expect(screen.getByText('domain:default/retail')).toBeInTheDocument();
    expect(seen.map(request => request.url.pathname)).toEqual([
      '/api/proxy/target/api/v1/graph/overview',
    ]);
    expect(screen.queryByTestId('target-graph-canvas')).toBeNull();
    expect(drawn).toHaveLength(0);
    expect(screen.getByTestId('target-snapshot-id')).toHaveTextContent(
      overview.snapshot.id,
    );
  });

  // Spec topology-visualization, "API text never rendered as HTML".
  it('Markup in an entity title', async () => {
    const nodes = neighborhood.data.nodes.map(node =>
      node.ref === 'resource:default/db'
        ? { ...node, title: '<img src=x onerror=alert(1)>' }
        : node,
    );
    server.use(
      replay('/graph/neighborhood', {
        ...neighborhood,
        data: { ...neighborhood.data, nodes },
      }),
    );

    const { container } = await render('?ref=resource%3Adefault%2Fdb');

    expect(await screen.findByTestId('target-explorer-centre')).toHaveTextContent(
      'Centred on <img src=x onerror=alert(1)>',
    );
    expect(container.querySelector('img')).toBeNull();
    await waitFor(() => expect(drawn).toHaveLength(1));
    expect(drawn[0].find(e => e.classes === 'centre')?.data.label).toBe(
      '<img src=x onerror=alert(1)>',
    );
  });

  // Spec topology-visualization, "Behaviour when the API is unavailable or unauthorized".
  it('Unauthorized', async () => {
    server.use(
      replay(
        '/graph/overview',
        () =>
          new Response(
            JSON.stringify({
              error: {
                name: 'AuthenticationError',
                message: 'Missing credentials',
                stack: 'AuthenticationError: Missing credentials\n    at /app/x.js:1:1',
              },
            }),
            { status: 401, headers: { 'content-type': 'application/json' } },
          ),
      ),
    );

    await render('');

    const alert = await screen.findByRole('alert');
    expect(alert).toHaveTextContent('Access was refused');
    expect(alert).toHaveTextContent('Sign in to Backstage');
    expect(alert).toHaveTextContent('contact the operator');
    expect(document.body).not.toHaveTextContent(/AuthenticationError|x\.js/);
    expect(screen.getByTestId('target-explorer-view')).toBeInTheDocument();
  });

  it('says so when the service refuses the token of the proxy', async () => {
    server.use(replay('/graph/neighborhood', () => problem(unauthorized)));

    await render('?ref=resource%3Adefault%2Fdb');

    expect(await screen.findByRole('alert')).toHaveTextContent('Access was refused');
    expect(drawn).toHaveLength(0);
  });

  it('shows the 404 of an entity that is not in the snapshot as text', async () => {
    server.use(replay('/graph/neighborhood', () => problem(notFound)));

    await render('?ref=component%3Adefault%2Fnope');

    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Not in the snapshot: `component:default/nope` is not an entity of the snapshot',
    );
  });

  // Spec topology-visualization, "One snapshot per view".
  it('Snapshot no longer held', async () => {
    const seen: Seen[] = [];
    server.use(
      replay(
        '/graph/neighborhood',
        url =>
          url.searchParams.has('snapshot') ? problem(snapshotNotHeld) : neighborhood,
        seen,
      ),
    );

    await render(`?ref=resource%3Adefault%2Fdb&snapshot=${'0'.repeat(64)}`);

    expect(await screen.findByRole('alert')).toHaveTextContent(
      'The data was refreshed',
    );
    expect(drawn).toHaveLength(0);
    await userEvent.click(
      screen.getByRole('button', { name: 'Reload on the current snapshot' }),
    );

    expect(await screen.findByTestId('target-snapshot-id')).toHaveTextContent(
      neighborhood.snapshot.id,
    );
    expect(seen).toHaveLength(2);
    expect(seen[1].url.searchParams.has('snapshot')).toBe(false);
  });
});
