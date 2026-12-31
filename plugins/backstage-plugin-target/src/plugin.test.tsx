import {
  registerMswTestHooks,
  renderTestApp,
} from '@backstage/frontend-test-utils';
import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { setupServer } from 'msw/node';
import plugin from '.';
import dossier from './__testUtils__/recorded/shared-database/dossier-db.json';
import routeNotFound from './__testUtils__/recorded/problems/route-not-found.json';
import neighborhood from './__testUtils__/recorded/shared-database/neighborhood-db.json';
import sharedDatabase from './__testUtils__/recorded/shared-database/targets.json';
import { problem, replay, testApi, type Seen } from './__testUtils__/api';

jest.mock('./components/GraphCanvas/cytoscape', () =>
  jest.requireActual('./__testUtils__/fakeCytoscape').fakeCytoscapeModule(),
);

// Spec topology-visualization, "Navigation entry and two views": the plugin as an
// application installs it, routed by the application.
// What the application shell of Backstage prints in jsdom, around any plugin: Material UI 4
// (JSS, findDOMNode) and the header and navigation of @backstage/ui (react-aria). None is of
// this plugin, whose views print nothing in their own tests. Anything else is still printed.
const SHELL_NOISE = [
  '[JSS] processedRuleToParse is not defined',
  'findDOMNode is deprecated',
  'A component changed from uncontrolled to controlled',
  '<Focusable> child must have an interactive ARIA role',
];

describe('the TARGET plugin', () => {
  const server = setupServer();
  registerMswTestHooks(server);

  beforeAll(() => {
    for (const level of ['warn', 'error'] as const) {
      // eslint-disable-next-line no-console
      const print = console[level];
      jest.spyOn(console, level).mockImplementation((...args: unknown[]) => {
        if (!SHELL_NOISE.some(noise => String(args[0]).includes(noise))) {
          print(...args);
        }
      });
    }
  });
  afterAll(() => jest.restoreAllMocks());

  it('provides one page, two views under it, and its API', () => {
    expect(plugin.getExtension('page:target')).toBeDefined();
    expect(plugin.getExtension('sub-page:target/targets')).toBeDefined();
    expect(plugin.getExtension('sub-page:target/explorer')).toBeDefined();
    expect(plugin.getExtension('api:target')).toBeDefined();
  });

  it('Entry opens the Targets view', async () => {
    server.use(replay('/targets', sharedDatabase));
    await renderTestApp({
      features: [plugin],
      apis: [testApi()],
      initialRouteEntries: ['/'],
    });

    await userEvent.click(await screen.findByRole('link', { name: 'TARGET' }));

    expect(await screen.findByTestId('target-targets-view')).toBeInTheDocument();
    expect(await screen.findByRole('link', { name: 'db' })).toBeInTheDocument();
    expect(screen.getAllByRole('link', { name: 'TARGET' }).length).toBeGreaterThan(0);
  });

  // Spec topology-visualization, "Experiments section in the dossier panel".
  it('Still two views', async () => {
    server.use(replay('/targets', sharedDatabase));
    await renderTestApp({
      features: [plugin],
      apis: [testApi()],
      initialRouteEntries: ['/target/targets'],
    });

    // The table is there, and with it the link of the view to the explorer.
    await screen.findByRole('link', { name: 'db' });
    expect(Object.keys(plugin.routes).sort()).toEqual(['explorer', 'root', 'targets']);
    expect(screen.getAllByRole('tab').map(tab => tab.textContent)).toEqual([
      'Targets',
      'Topology Explorer',
    ]);
    expect(
      new Set(
        screen
          .getAllByRole('link')
          .map(link => link.getAttribute('href') ?? '')
          .filter(href => /^\/target(\/|$)/.test(href) && !href.includes('?')),
      ),
    ).toEqual(new Set(['/target', '/target/explorer']));
  });

  it('Explorer has its own address', async () => {
    const seen: Seen[] = [];
    server.use(replay('/graph/neighborhood', neighborhood, seen));
    await renderTestApp({
      features: [plugin],
      apis: [testApi()],
      initialRouteEntries: ['/target/explorer?ref=resource%3Adefault%2Fdb'],
    });

    expect(await screen.findByTestId('target-explorer-centre')).toHaveTextContent(
      'Centred on db',
    );
    expect(seen[0].url.searchParams.get('ref')).toBe('resource:default/db');
  });

  // Spec topology-visualization, "Dossier panel", scenario "From dossier to explorer", in
  // the application: the name of a target opens its dossier, whose link opens the explorer.
  it('reaches the Topology Explorer from the Targets view, through the dossier of a target', async () => {
    const seen: Seen[] = [];
    server.use(
      replay('/targets', sharedDatabase),
      replay('/dossier', dossier, seen),
      replay('/graph/neighborhood', neighborhood, seen),
      replay('/proposal', () => problem(routeNotFound)),
      replay('/proposals', () => problem(routeNotFound)),
    );
    await renderTestApp({
      features: [plugin],
      apis: [testApi()],
      initialRouteEntries: ['/target/targets'],
    });

    await userEvent.click(await screen.findByRole('link', { name: 'db' }));
    expect(
      await screen.findByRole('heading', { name: 'Dossier of db' }),
    ).toBeInTheDocument();
    await userEvent.click(
      screen.getByRole('link', { name: 'Open in the Topology Explorer' }),
    );

    expect(seen.map(request => request.url.searchParams.get('snapshot'))).toEqual([
      sharedDatabase.snapshot.id,
      sharedDatabase.snapshot.id,
    ]);
    expect(await screen.findByTestId('target-explorer-centre')).toHaveTextContent(
      'Centred on db',
    );
    expect(screen.getByTestId('target-snapshot-id')).toHaveTextContent(
      sharedDatabase.snapshot.id,
    );
  });
});
