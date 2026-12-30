import {
  registerMswTestHooks,
  renderInTestApp,
} from '@backstage/frontend-test-utils';
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { JsonBodyType } from 'msw';
import { setupServer } from 'msw/node';
import { canvas, created, reset } from '../../__testUtils__/fakeCytoscape';
import islandsOverview from '../../__testUtils__/recorded/disconnected/overview.json';
import islandsA1 from '../../__testUtils__/recorded/disconnected/neighborhood-a1.json';
import islandsPath from '../../__testUtils__/recorded/disconnected/path-a1-b2.json';
import islandsSearch from '../../__testUtils__/recorded/disconnected/targets-search-b2.json';
import largeHub from '../../__testUtils__/recorded/generated-large/neighborhood-hub.json';
import largeOverview from '../../__testUtils__/recorded/generated-large/overview.json';
import largeSearch from '../../__testUtils__/recorded/generated-large/targets-search.json';
import chainA from '../../__testUtils__/recorded/linear-chain/neighborhood-a.json';
import chainC from '../../__testUtils__/recorded/linear-chain/neighborhood-c.json';
import chainCDependents from '../../__testUtils__/recorded/linear-chain/neighborhood-c-dependents.json';
import chainPath from '../../__testUtils__/recorded/linear-chain/path-a-d.json';
import multiS from '../../__testUtils__/recorded/multi-path/neighborhood-s.json';
import multiPath from '../../__testUtils__/recorded/multi-path/path-s-t.json';
import noSnapshot from '../../__testUtils__/recorded/problems/no-snapshot.json';
import notFound from '../../__testUtils__/recorded/problems/not-found.json';
import snapshotNotHeld from '../../__testUtils__/recorded/problems/snapshot-not-held.json';
import unauthorized from '../../__testUtils__/recorded/problems/unauthorized.json';
import neighborhood from '../../__testUtils__/recorded/shared-database/neighborhood-db.json';
import o1 from '../../__testUtils__/recorded/shared-database/neighborhood-o1.json';
import o1NoInfrastructure from '../../__testUtils__/recorded/shared-database/neighborhood-o1-no-infrastructure.json';
import starHub from '../../__testUtils__/recorded/star/neighborhood-h.json';
import starLeaf from '../../__testUtils__/recorded/star/neighborhood-s1.json';
import { problem, replay, testApi, type Seen } from '../../__testUtils__/api';
import { targetsRouteRef } from '../../routes';
import { ExplorerView } from './ExplorerView';

// The canvas needs a browser: what the view hands to Cytoscape.js is what is checked here.
jest.mock('../../components/GraphCanvas/cytoscape', () =>
  jest.requireActual('../../__testUtils__/fakeCytoscape').fakeCytoscapeModule(),
);

const drawnNodes = () => canvas().nodes().map(e => String(e.data.id));
const drawnEdges = () => canvas().edges().map(e => String(e.data.id));
/** Answers a neighbourhood request by the entity it is centred on. */
const byRef =
  (answers: Record<string, unknown>) =>
  (url: URL): JsonBodyType => {
    const answer = answers[url.searchParams.get('ref') ?? ''];
    if (!answer) {
      throw new Error(`no recorded neighborhood for ${url.search}`);
    }
    return answer as JsonBodyType;
  };

const render = (search: string) =>
  renderInTestApp(<ExplorerView />, {
    apis: [testApi()],
    mountedRoutes: { '/target/targets': targetsRouteRef },
    mountPath: '/target/explorer',
    initialRouteEntries: [`/target/explorer${search}`],
  });

describe('ExplorerView', () => {
  const server = setupServer();
  registerMswTestHooks(server);
  beforeEach(() => {
    reset();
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
    await waitFor(() => expect(created).toHaveLength(1));
    expect(canvas().nodes()).toHaveLength(5);
    expect(canvas().edges()).toHaveLength(4);
    expect(canvas().definitions.find(e => e.classes === 'centre')?.data.id).toBe(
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
      '5 entities and 4 declared dependency edges drawn: 9 elements',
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
  it('Start from search', async () => {
    const seen: Seen[] = [];
    server.use(
      replay('/graph/overview', largeOverview, seen),
      replay('/targets', largeSearch, seen),
      replay('/graph/neighborhood', largeHub, seen),
    );
    await render('');
    await screen.findByTestId('target-explorer-empty');

    await userEvent.type(
      screen.getByRole('searchbox', { name: 'Find an entity by name' }),
      'db-0000{Enter}',
    );

    // The search is the targets endpoint, by name, on the snapshot of the view.
    const results = await screen.findByRole('list', { name: 'Search results' });
    expect(seen[1].url.pathname).toMatch(/\/api\/v1\/targets$/);
    expect(seen[1].url.searchParams.get('q')).toBe('db-0000');
    expect(seen[1].url.searchParams.get('limit')).toBe('10');
    expect(seen[1].url.searchParams.get('snapshot')).toBe(largeOverview.snapshot.id);
    expect(within(results).getAllByRole('listitem')).toHaveLength(5);
    expect(screen.getByTestId('target-explorer-search-results')).toHaveTextContent(
      '5 targets have "db-0000" in their name or title.',
    );

    await userEvent.click(
      within(results).getByRole('button', { name: 'Centre the explorer on db-00001' }),
    );

    // The neighbourhood of that entity is requested and drawn, on the same snapshot.
    expect(await screen.findByTestId('target-explorer-centre')).toHaveTextContent(
      'Centred on db-00001',
    );
    expect(seen).toHaveLength(3);
    expect(seen[2].url.searchParams.get('ref')).toBe('resource:default/db-00001');
    expect(seen[2].url.searchParams.get('snapshot')).toBe(largeOverview.snapshot.id);
    await waitFor(() => expect(created).toHaveLength(1));
    expect(canvas().nodes().length + canvas().edges().length).toBeLessThanOrEqual(500);
    expect(canvas().nodes()).toHaveLength(largeHub.data.nodes.length);
  });

  it('No entity chosen', async () => {
    const seen: Seen[] = [];
    server.use(
      replay('/graph/overview', islandsOverview, seen),
      replay('/graph/neighborhood', islandsA1, seen),
    );

    await render('');

    expect(await screen.findByTestId('target-explorer-empty')).toHaveTextContent(
      'No entity is chosen',
    );
    // The aggregated overview and the search field are shown.
    expect(
      screen.getByRole('searchbox', { name: 'Find an entity by name' }),
    ).toBeInTheDocument();
    const systems = screen.getByRole('table', { name: 'Entities by declared system' });
    const row = within(systems).getByText('system:default/disconnected').closest('tr')!;
    expect(within(row).getByText('6')).toBeInTheDocument();
    expect(
      within(screen.getByRole('table', { name: 'Entities by declared domain' })).getByText(
        'not declared',
      ),
    ).toBeInTheDocument();
    expect(screen.getByTestId('target-explorer-overview')).toHaveTextContent(
      'No declared dependency edge joins two different systems.',
    );
    // No individual entity is requested, listed or drawn.
    expect(seen.map(request => request.url.pathname)).toEqual([
      '/api/proxy/target/api/v1/graph/overview',
    ]);
    expect(screen.queryByTestId('target-graph-canvas')).toBeNull();
    expect(created).toHaveLength(0);
    expect(document.body).not.toHaveTextContent('component:default/a1');
    expect(screen.getByTestId('target-snapshot-id')).toHaveTextContent(
      islandsOverview.snapshot.id,
    );
  });

  it('cuts a long overview and says how much is not shown', async () => {
    server.use(replay('/graph/overview', largeOverview));

    await render('');

    const overview = await screen.findByTestId('target-explorer-overview');
    const systems = within(overview).getByRole('table', {
      name: 'Entities by declared system',
    });
    expect(within(systems).getAllByRole('row')).toHaveLength(21);
    expect(within(overview).getAllByTestId('target-not-shown')[0]).toHaveTextContent(
      `${largeOverview.data.bySystem.groups.length - 20} more not shown.`,
    );
    // An edge between two systems is said with "requires", the system that requires first.
    const edges = within(overview).getByRole('table', {
      name: 'Declared dependency edges between systems',
    });
    expect(within(edges).getAllByText('requires')).toHaveLength(20);
  });

  // Spec topology-visualization, "Neighborhood expansion with truncation shown".
  it('Expanding a leaf of the star', async () => {
    const seen: Seen[] = [];
    server.use(
      replay(
        '/graph/neighborhood',
        byRef({ 'component:default/s1': starLeaf, 'resource:default/h': starHub }),
        seen,
      ),
    );
    await render('?ref=component%3Adefault%2Fs1');
    await waitFor(() => expect(created).toHaveLength(1));
    expect(drawnNodes()).toEqual(['component:default/s1', 'resource:default/h']);
    expect(seen[0].url.searchParams.get('depth')).toBe('1');
    expect(screen.getByTestId('target-explorer-partial')).toBeInTheDocument();

    // The hub is selected on the canvas, then expanded: the API is asked again.
    act(() => canvas().tap('resource:default/h'));
    expect(screen.getByTestId('target-explorer-details')).toHaveTextContent('Selected: h');
    await userEvent.click(screen.getByRole('button', { name: 'Expand its neighbors' }));

    await waitFor(() => expect(drawnNodes()).toHaveLength(6));
    expect(seen).toHaveLength(2);
    expect(seen[1].url.searchParams.get('ref')).toBe('resource:default/h');
    expect(seen[1].url.searchParams.get('depth')).toBe('1');
    expect(seen[1].url.searchParams.get('snapshot')).toBe(starLeaf.snapshot.id);
    // The other leaves are added; the original leaf and the hub remain.
    expect(drawnNodes()).toEqual([
      'component:default/s1',
      'component:default/s2',
      'component:default/s3',
      'component:default/s4',
      'component:default/s5',
      'resource:default/h',
    ]);
    expect(drawnEdges()).toHaveLength(5);
    // The hub stays selected, and nothing is called partial any more.
    expect(screen.getByTestId('target-explorer-details')).toHaveTextContent('Selected: h');
    expect(screen.queryByTestId('target-explorer-partial')).toBeNull();
  });

  it('Truncated hub', async () => {
    server.use(replay('/graph/neighborhood', largeHub));

    await render('?ref=resource%3Adefault%2Fdb-00001');

    // A visible notice says the neighbourhood is partial, with the counts of the API.
    const notice = await screen.findByTestId('target-explorer-partial');
    expect(largeHub.data.truncated).toBe(true);
    const withHidden = largeHub.data.nodes.filter(node => node.hiddenNeighbors > 0);
    expect(notice).toHaveTextContent('This neighborhood is partial');
    expect(notice).toHaveTextContent(
      `${withHidden.length} of the entities drawn have neighbors that are not shown`,
    );
    expect(notice).toHaveTextContent(`${largeHub.data.hiddenEdges} more not shown`);
    expect(screen.getByTestId('target-explorer-summary')).toHaveTextContent(
      '250 entities and 250 declared dependency edges drawn: 500 elements',
    );
    // Each node with hidden neighbours shows their count: on the canvas and in the text.
    await waitFor(() => expect(created).toHaveLength(1));
    for (const node of withHidden) {
      const element = canvas().definitions.find(e => e.data.id === node.ref)!;
      expect(element.data.label).toContain(`+${node.hiddenNeighbors} not shown`);
    }
    // Too many entities for boxes that stay apart: none is drawn, and the view says so.
    expect(canvas().boxes()).toEqual([]);
    expect(screen.getByTestId('target-explorer-no-boxes')).toHaveTextContent(
      'No box is drawn: the canvas holds 250 entities, and boxes are drawn around up to 60.',
    );
    const table = screen.getByRole('table', { name: 'Entities drawn' });
    const hub = within(table).getByText('resource:default/db-00001').closest('tr')!;
    const centre = largeHub.data.nodes.find(node => node.ref === largeHub.data.query.ref)!;
    expect(hub).toHaveTextContent(`${centre.hiddenNeighbors} more not shown`);
    expect(within(table).getAllByText(/^\d+ more not shown$/)).toHaveLength(
      withHidden.length,
    );
  });

  it('Node details', async () => {
    server.use(replay('/graph/neighborhood', o1));
    await render('?ref=component%3Adefault%2Fo1');
    await waitFor(() => expect(created).toHaveLength(1));

    act(() => canvas().tap('resource:default/db'));

    // Its name, kind, type, owner, system and labels, with a link to its dossier.
    const details = screen.getByTestId('target-explorer-details');
    expect(details).toHaveTextContent('Selected: db');
    const fact = (name: string) =>
      within(details).getByText(name).closest('dt')!.nextElementSibling;
    expect(fact('Entity')).toHaveTextContent('resource:default/db');
    expect(fact('Kind')).toHaveTextContent('resource');
    expect(fact('Declared type')).toHaveTextContent('database');
    expect(fact('Declared owner')).toHaveTextContent('group:default/team-data');
    expect(fact('Declared system')).toHaveTextContent('system:default/data');
    expect(fact('Domain declared by the system')).toHaveTextContent('domain:default/retail');
    expect(screen.getByTestId('target-explorer-details-labels')).toHaveTextContent(
      'Potential SPOF',
    );
    expect(screen.getByTestId('target-explorer-details-labels')).toHaveTextContent(
      'Shared resource',
    );
    const dossier = within(details).getByRole('link', { name: 'Dossier of this entity' });
    expect(decodeURIComponent(dossier.getAttribute('href') ?? '')).toContain(
      'resource:default/db',
    );
    expect(canvas().decorated('selected')).toEqual(['resource:default/db']);
    // Selecting changes how the canvas looks, not what is on it: no new layout.
    expect(created).toHaveLength(1);
  });

  it('tells the impact side from the exposure side, in words and on the canvas', async () => {
    server.use(replay('/graph/neighborhood', o1));

    await render('?ref=component%3Adefault%2Fo1');

    // w requires o1, and o1 requires db.
    const sides = await screen.findByTestId('target-explorer-sides');
    expect(sides).toHaveTextContent(
      'Impact side, solid outline: the entities drawn that require o1, directly or through chains of the edges drawn.',
    );
    expect(sides).toHaveTextContent(
      'Exposure side, dashed outline: the entities drawn that o1 requires, directly or through chains of the edges drawn.',
    );
    expect(sides).toHaveTextContent(
      'the blast radius of an entity, an upper bound over declared dependencies, is in its dossier.',
    );
    await waitFor(() => expect(created).toHaveLength(1));
    expect(canvas().decorated('impact')).toEqual([
      'component:default/w',
      'component:default/w technical component:default/o1',
    ]);
    expect(canvas().decorated('exposure')).toEqual([
      'resource:default/db',
      'component:default/o1 infrastructure resource:default/db',
    ]);
    const table = screen.getByRole('table', { name: 'Entities drawn' });
    expect(within(table).getByText('requires o1 (impact side)')).toBeInTheDocument();
    expect(within(table).getByText('required by o1 (exposure side)')).toBeInTheDocument();
  });

  it('shows the same neighborhood as text, reachable with the keyboard', async () => {
    server.use(replay('/graph/neighborhood', o1));
    await render('?ref=component%3Adefault%2Fo1');
    await waitFor(() => expect(created).toHaveLength(1));

    // Every entity and every edge of the canvas is a row, the edge said with "requires".
    const entities = screen.getByRole('table', { name: 'Entities drawn' });
    expect(within(entities).getAllByRole('row')).toHaveLength(1 + canvas().nodes().length);
    const dependencies = screen.getByRole('table', { name: 'Declared dependencies drawn' });
    const rows = within(dependencies).getAllByRole('row').slice(1);
    expect(rows.map(row => row.textContent)).toEqual([
      'ocomponent:default/o1requiresdbresource:default/dbinfrastructure'.replace(/^o/, 'o1'),
      'wcomponent:default/wrequireso1component:default/o1technical',
    ]);
    expect(screen.getByTestId('target-graph-canvas')).toHaveAccessibleName(
      /listed as text below/,
    );

    // The name of an entity is a button: the keyboard selects what a tap selects.
    const w = within(entities).getByRole('button', { name: 'w' });
    w.focus();
    await userEvent.keyboard('{Enter}');

    expect(screen.getByTestId('target-explorer-details')).toHaveTextContent('Selected: w');
    expect(w).toHaveAttribute('aria-pressed', 'true');
    expect(canvas().decorated('selected')).toEqual(['component:default/w']);
  });

  // Spec topology-visualization, "Relation class filters and direction display".
  it('Direction on the linear chain', async () => {
    const seen: Seen[] = [];
    server.use(
      replay(
        '/graph/neighborhood',
        url =>
          url.searchParams.get('direction') === 'dependents' ? chainCDependents : chainC,
        seen,
      ),
    );
    await render('?ref=component%3Adefault%2Fc');
    await waitFor(() => expect(created).toHaveLength(1));
    expect(seen[0].url.searchParams.get('direction')).toBe('both');
    expect(drawnNodes()).toEqual([
      'component:default/b',
      'component:default/c',
      'component:default/d',
    ]);

    await userEvent.click(screen.getByRole('button', { name: /Direction/ }));
    await userEvent.click(
      await screen.findByRole('option', { name: 'Dependents: what requires it' }),
    );

    // Only the nodes that can reach the middle node are drawn.
    await waitFor(() =>
      expect(drawnNodes()).toEqual(['component:default/b', 'component:default/c']),
    );
    expect(seen[1].url.searchParams.get('direction')).toBe('dependents');
    expect(seen[1].url.searchParams.get('snapshot')).toBe(chainC.snapshot.id);
    // Each arrow points toward what is required: b requires c.
    expect(canvas().edges().map(e => e.data)).toEqual([
      {
        id: 'component:default/b technical component:default/c',
        source: 'component:default/b',
        target: 'component:default/c',
        class: 'technical',
        label: 'requires (technical)',
        labelAt: 'source',
      },
    ]);
    expect(screen.getByTestId('target-explorer-legend')).toHaveTextContent(
      'An arrow goes from the entity that requires to the entity that is required: A requires B.',
    );
  });

  it('Class filter', async () => {
    const seen: Seen[] = [];
    server.use(
      replay(
        '/graph/neighborhood',
        url => (url.searchParams.has('classes') ? o1NoInfrastructure : o1),
        seen,
      ),
    );
    await render('?ref=component%3Adefault%2Fo1');
    await waitFor(() => expect(created).toHaveLength(1));
    expect(seen[0].url.searchParams.has('classes')).toBe(false);
    expect(canvas().edges().map(e => e.data.class)).toContain('infrastructure');

    await userEvent.click(screen.getByRole('checkbox', { name: 'Infrastructure' }));

    // The neighbourhood is requested without that class, and no such edge is drawn.
    await waitFor(() => expect(seen).toHaveLength(2));
    expect(seen[1].url.searchParams.getAll('classes')).toEqual([
      'technical',
      'api-consumption',
      'api-provision',
    ]);
    await waitFor(() =>
      expect(drawnEdges()).toEqual(['component:default/w technical component:default/o1']),
    );
    expect(drawnNodes()).toEqual(['component:default/o1', 'component:default/w']);
  });

  it('asks nothing of the API when no class is chosen', async () => {
    const seen: Seen[] = [];
    server.use(replay('/graph/neighborhood', o1, seen));
    await render('?ref=component%3Adefault%2Fo1');
    await waitFor(() => expect(created).toHaveLength(1));

    for (const name of ['Technical', 'Infrastructure', 'API consumption', 'API provision']) {
      await userEvent.click(screen.getByRole('checkbox', { name }));
    }

    expect(await screen.findByTestId('target-explorer-no-classes')).toHaveTextContent(
      'No relation class is chosen',
    );
    expect(screen.queryByTestId('target-graph-canvas')).toBeNull();
    // Three requests with fewer classes, none with no class at all.
    expect(seen.every(request => request.url.searchParams.get('ref'))).toBe(true);
    expect(
      seen.slice(1).every(request => request.url.searchParams.getAll('classes').length > 0),
    ).toBe(true);
  });

  it('Ownership is not an edge', async () => {
    server.use(replay('/graph/neighborhood', o1));

    await render('?ref=component%3Adefault%2Fo1');

    await waitFor(() => expect(created).toHaveLength(1));
    // The fixture declares owners, systems and a domain for these entities.
    expect(o1.data.nodes.every(node => node.owner && node.system && node.domain)).toBe(true);
    // Every edge drawn is a dependency edge of the answer, between two entities.
    const entities = new Set(o1.data.nodes.map(node => node.ref));
    expect(canvas().edges().map(e => e.data.id)).toEqual(o1.data.edges.map(edge => edge.id));
    for (const edge of canvas().edges()) {
      expect(entities.has(edge.data.source)).toBe(true);
      expect(entities.has(edge.data.target)).toBe(true);
      expect(['technical', 'infrastructure', 'api-consumption', 'api-provision']).toContain(
        edge.data.class,
      );
    }
    // No owner is a node, and a box is a container, never the end of an edge.
    expect(canvas().definitions.some(e => String(e.data.id).includes('group:'))).toBe(false);
    // Owners appear only as attributes: in the details and in the text.
    expect(screen.getByTestId('target-explorer-details')).toHaveTextContent(
      'Declared ownergroup:default/team-orders',
    );
    expect(
      within(screen.getByRole('table', { name: 'Entities drawn' })).getByText(
        'group:default/team-data',
      ),
    ).toBeInTheDocument();
    expect(screen.getByTestId('target-explorer-legend')).toHaveTextContent(
      'Containment and ownership are attributes: neither is ever an arrow.',
    );
  });

  // Spec topology-visualization, "Path highlighting".
  it('Path along the chain', async () => {
    const seen: Seen[] = [];
    server.use(
      replay('/graph/neighborhood', chainA),
      replay('/graph/path', chainPath, seen),
      replay('/targets', {
        ...islandsSearch,
        data: {
          ...islandsSearch.data,
          targets: [{ ...islandsSearch.data.targets[0], ref: 'component:default/d', name: 'd' }],
        },
      }),
    );
    await render('?ref=component%3Adefault%2Fa');
    await waitFor(() => expect(created).toHaveLength(1));

    // From the selected entity (the first node) to an entity found by name (the last).
    await userEvent.click(screen.getByRole('button', { name: 'Path from here' }));
    await userEvent.type(
      screen.getByRole('searchbox', { name: 'Find an entity by name' }),
      'd{Enter}',
    );
    await userEvent.click(await screen.findByRole('button', { name: 'Path to d' }));
    expect(screen.getByTestId('target-explorer-path-ends')).toHaveTextContent(
      'From (requires): component:default/a. To (is required): component:default/d.',
    );
    await userEvent.click(
      screen.getByRole('button', { name: 'Show the declared dependency path' }),
    );

    // Every node and edge of the chain is highlighted, added where it was not drawn.
    await screen.findByTestId('target-explorer-path-found');
    expect(seen[0].url.searchParams.get('from')).toBe('component:default/a');
    expect(seen[0].url.searchParams.get('to')).toBe('component:default/d');
    expect(seen[0].url.searchParams.get('snapshot')).toBe(chainA.snapshot.id);
    await waitFor(() => expect(canvas().decorated('on-path')).toHaveLength(7));
    expect(canvas().decorated('on-path')).toEqual([
      'component:default/a',
      'component:default/b',
      'component:default/c',
      'component:default/d',
      'component:default/a technical component:default/b',
      'component:default/b technical component:default/c',
      'component:default/c technical component:default/d',
    ]);
    expect(canvas().decorated('subdued')).toEqual([]);
    expect(screen.getByTestId('target-explorer-path-found')).toHaveTextContent(
      'a requires d through 3 declared dependency edges.',
    );
    expect(
      within(
        screen.getByRole('list', { name: 'The entities of the path, each requiring the next' }),
      ).getAllByRole('listitem'),
    ).toHaveLength(4);
  });

  it('No path between islands', async () => {
    server.use(
      replay('/graph/neighborhood', islandsA1),
      replay('/graph/path', islandsPath),
      replay('/targets', islandsSearch),
    );
    await render('?ref=component%3Adefault%2Fa1');
    await waitFor(() => expect(created).toHaveLength(1));
    const before = drawnNodes();

    await userEvent.click(screen.getByRole('button', { name: 'Path from here' }));
    await userEvent.type(
      screen.getByRole('searchbox', { name: 'Find an entity by name' }),
      'b2{Enter}',
    );
    await userEvent.click(await screen.findByRole('button', { name: 'Path to b2' }));
    await userEvent.click(
      screen.getByRole('button', { name: 'Show the declared dependency path' }),
    );

    // The interface says that no declared dependency path exists, and highlights nothing.
    expect(await screen.findByTestId('target-explorer-no-path')).toHaveTextContent(
      'No declared dependency path exists from a1 to component:default/b2',
    );
    expect(canvas().decorated('on-path')).toEqual([]);
    expect(canvas().decorated('subdued')).toEqual([]);
    expect(drawnNodes()).toEqual(before);
    expect(screen.queryByTestId('target-explorer-path-found')).toBeNull();
  });

  it('One path shown among several', async () => {
    server.use(
      replay('/graph/neighborhood', multiS),
      replay('/graph/path', multiPath),
    );
    await render('?ref=component%3Adefault%2Fs');
    await waitFor(() => expect(created).toHaveLength(1));

    await userEvent.click(screen.getByRole('button', { name: 'Path from here' }));
    await userEvent.click(
      within(screen.getByRole('table', { name: 'Entities drawn' })).getByRole('button', {
        name: 't',
      }),
    );
    await userEvent.click(screen.getByRole('button', { name: 'Path to here' }));
    await userEvent.click(
      screen.getByRole('button', { name: 'Show the declared dependency path' }),
    );

    // Exactly the path the API returned is highlighted, and it is not called the only one.
    const found = await screen.findByTestId('target-explorer-path-found');
    await waitFor(() =>
      expect(canvas().decorated('on-path')).toEqual([
        'component:default/s',
        'component:default/t',
        'component:default/s technical component:default/t',
      ]),
    );
    expect(found).toHaveTextContent('This is the one path the API returns');
    expect(found).not.toHaveTextContent(/only path|unique|single/i);
    // The other declared edges stay on the canvas, subdued.
    expect(canvas().decorated('subdued')).toContain(
      'component:default/s technical component:default/m',
    );
    expect(drawnEdges()).toHaveLength(4);
  });

  // Spec topology-visualization, "Compound nodes with grouping toggle".
  it('Grouped by system', async () => {
    server.use(replay('/graph/neighborhood', o1));

    await render('?ref=component%3Adefault%2Fo1');

    await waitFor(() => expect(created).toHaveLength(1));
    expect(screen.getByRole('switch', { name: 'Group by system and domain' })).toBeChecked();
    // The entities of each system are inside a box labelled with the system name.
    expect(canvas().boxes().map(e => e.data.label)).toEqual([
      'Domain retail',
      'System data',
      'System orders',
      'System storefront',
    ]);
    const parent = (id: string) =>
      canvas().definitions.find(e => e.data.id === id)?.data.parent;
    expect(parent('component:default/o1')).toBe('system box system:default/orders');
    expect(parent('resource:default/db')).toBe('system box system:default/data');
    expect(parent('system box system:default/orders')).toBe('domain box domain:default/retail');
    expect(screen.queryByTestId('target-explorer-no-boxes')).toBeNull();
  });

  it('Toggle off', async () => {
    const seen: Seen[] = [];
    server.use(replay('/graph/neighborhood', o1, seen));
    await render('?ref=component%3Adefault%2Fo1');
    await waitFor(() => expect(created).toHaveLength(1));
    const nodes = drawnNodes();
    const edges = drawnEdges();

    await userEvent.click(screen.getByRole('switch', { name: 'Group by system and domain' }));

    // The same nodes and edges, without enclosing boxes, and without a request.
    await waitFor(() => expect(canvas().boxes()).toEqual([]));
    expect(drawnNodes()).toEqual(nodes);
    expect(drawnEdges()).toEqual(edges);
    expect(canvas().nodes().some(e => 'parent' in e.data)).toBe(false);
    expect(seen).toHaveLength(1);
  });

  // Spec topology-visualization, "Wording rules visible in the interface".
  it('Exclusions stated', async () => {
    server.use(replay('/graph/neighborhood', o1));

    await render('?ref=component%3Adefault%2Fo1');

    expect(await screen.findByTestId('target-excluded')).toHaveTextContent(
      'library components (1)',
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
    await waitFor(() => expect(created).toHaveLength(1));
    expect(canvas().definitions.find(e => e.classes === 'centre')?.data.label).toBe(
      '<img src=x onerror=alert(1)>',
    );
    // The details and the text alternative carry the same title, as text.
    expect(screen.getByTestId('target-explorer-details')).toHaveTextContent(
      'Selected: <img src=x onerror=alert(1)>',
    );
    expect(
      within(screen.getByRole('table', { name: 'Entities drawn' })).getByRole('button', {
        name: '<img src=x onerror=alert(1)>',
      }),
    ).toBeInTheDocument();
    expect(container.querySelector('script, iframe, object, embed')).toBeNull();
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
    expect(created).toHaveLength(0);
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
    expect(created).toHaveLength(0);
    await userEvent.click(
      screen.getByRole('button', { name: 'Reload on the current snapshot' }),
    );

    expect(await screen.findByTestId('target-snapshot-id')).toHaveTextContent(
      neighborhood.snapshot.id,
    );
    expect(seen).toHaveLength(2);
    expect(seen[1].url.searchParams.has('snapshot')).toBe(false);
  });

  it('Refresh while a view is open', async () => {
    const seen: Seen[] = [];
    server.use(
      replay(
        '/graph/neighborhood',
        byRef({ 'component:default/s1': starLeaf, 'resource:default/h': starHub }),
        seen,
      ),
      replay('/graph/path', chainPath, seen),
      replay('/targets', islandsSearch, seen),
    );
    await render('?ref=component%3Adefault%2Fs1');
    await waitFor(() => expect(created).toHaveLength(1));

    // Whatever the service ingests meanwhile, every later request names the first snapshot.
    await userEvent.click(screen.getByRole('button', { name: 'Expand its neighbors' }));
    await waitFor(() => expect(seen).toHaveLength(2));
    await userEvent.type(
      screen.getByRole('searchbox', { name: 'Find an entity by name' }),
      'b2{Enter}',
    );
    await screen.findByRole('list', { name: 'Search results' });

    expect(seen.slice(1).map(request => request.url.searchParams.get('snapshot'))).toEqual([
      starLeaf.snapshot.id,
      starLeaf.snapshot.id,
    ]);
    expect(screen.getByTestId('target-snapshot-id')).toHaveTextContent(starLeaf.snapshot.id);
  });

  it('drops the canvas when an expansion finds the snapshot gone, and mixes nothing', async () => {
    const seen: Seen[] = [];
    server.use(
      replay(
        '/graph/neighborhood',
        url =>
          url.searchParams.get('ref') === 'resource:default/h' &&
          url.searchParams.has('snapshot')
            ? problem(snapshotNotHeld)
            : byRef({ 'component:default/s1': starLeaf })(url),
        seen,
      ),
    );
    await render('?ref=component%3Adefault%2Fs1');
    await waitFor(() => expect(created).toHaveLength(1));
    act(() => canvas().tap('resource:default/h'));

    await userEvent.click(screen.getByRole('button', { name: 'Expand its neighbors' }));

    expect(await screen.findByRole('alert')).toHaveTextContent('The data was refreshed');
    expect(screen.queryByTestId('target-graph-canvas')).toBeNull();
    expect(screen.queryByTestId('target-snapshot-id')).toBeNull();
    await userEvent.click(
      screen.getByRole('button', { name: 'Reload on the current snapshot' }),
    );

    expect(await screen.findByTestId('target-explorer-centre')).toHaveTextContent(
      'Centred on s1',
    );
    expect(seen[seen.length - 1].url.searchParams.has('snapshot')).toBe(false);
  });

  it('keeps the canvas when an expansion fails for another reason, and says why', async () => {
    let down = false;
    server.use(
      replay('/graph/neighborhood', url =>
        down
          ? problem(noSnapshot)
          : byRef({ 'component:default/s1': starLeaf, 'resource:default/h': starHub })(url),
      ),
    );
    await render('?ref=component%3Adefault%2Fs1');
    await waitFor(() => expect(created).toHaveLength(1));
    down = true;

    await userEvent.click(screen.getByRole('button', { name: 'Expand its neighbors' }));

    const alert = await screen.findByRole('alert');
    expect(screen.getByTestId('target-graph-canvas')).toBeInTheDocument();
    expect(drawnNodes()).toHaveLength(2);
    down = false;
    await userEvent.click(within(alert).getByRole('button', { name: 'Retry' }));
    await waitFor(() => expect(screen.queryByRole('alert')).toBeNull());
  });

  // Spec topology-visualization, "Behaviour when the API is unavailable or unauthorized".
  it('Service down', async () => {
    server.use(replay('/graph/neighborhood', () => problem(noSnapshot)));

    await render('?ref=component%3Adefault%2Fs1');

    const alert = await screen.findByRole('alert');
    expect(alert).toHaveTextContent('TARGET is unavailable');
    expect(within(alert).getByRole('button', { name: 'Retry' })).toBeInTheDocument();
    expect(screen.queryByTestId('target-graph-canvas')).toBeNull();
    expect(created).toHaveLength(0);
  });

  it('Retry succeeds', async () => {
    let down = true;
    server.use(
      replay('/graph/neighborhood', () => (down ? problem(noSnapshot) : starLeaf)),
    );
    await render('?ref=component%3Adefault%2Fs1');
    const alert = await screen.findByRole('alert');
    down = false;

    await userEvent.click(within(alert).getByRole('button', { name: 'Retry' }));

    expect(await screen.findByTestId('target-explorer-centre')).toHaveTextContent(
      'Centred on s1',
    );
    expect(screen.queryByRole('alert')).toBeNull();
    await waitFor(() => expect(drawnNodes()).toHaveLength(2));
  });
});
