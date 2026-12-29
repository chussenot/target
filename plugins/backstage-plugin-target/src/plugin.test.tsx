import {
  registerMswTestHooks,
  renderTestApp,
} from '@backstage/frontend-test-utils';
import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { setupServer } from 'msw/node';
import plugin from '.';
import coverage from './__testUtils__/recorded/shared-database/coverage.json';
import neighborhood from './__testUtils__/recorded/shared-database/neighborhood-db.json';
import overview from './__testUtils__/recorded/shared-database/overview.json';
import sharedDatabase from './__testUtils__/recorded/shared-database/targets.json';
import { replay, testApi, type Seen } from './__testUtils__/api';

jest.mock('./components/GraphCanvas/cytoscape', () => ({
  loadCytoscape: () => Promise.resolve(() => ({ destroy: () => {} })),
}));

// Spec topology-visualization, "Navigation entry and two views": the plugin as an
// application installs it, routed by the application.
describe('the TARGET plugin', () => {
  const server = setupServer();
  registerMswTestHooks(server);

  it('provides one page, two views under it, and its API', () => {
    expect(plugin.getExtension('page:target')).toBeDefined();
    expect(plugin.getExtension('sub-page:target/targets')).toBeDefined();
    expect(plugin.getExtension('sub-page:target/explorer')).toBeDefined();
    expect(plugin.getExtension('api:target')).toBeDefined();
  });

  it('Entry opens the Targets view', async () => {
    server.use(
      replay('/targets', sharedDatabase),
      replay('/graph/overview', overview),
      replay('/coverage', coverage),
    );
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

  it('reaches the Topology Explorer from the Targets view', async () => {
    server.use(
      replay('/targets', sharedDatabase),
      replay('/graph/overview', overview),
      replay('/coverage', coverage),
      replay('/graph/neighborhood', neighborhood),
    );
    await renderTestApp({
      features: [plugin],
      apis: [testApi()],
      initialRouteEntries: ['/target/targets'],
    });

    await userEvent.click(await screen.findByRole('link', { name: 'db' }));

    expect(await screen.findByTestId('target-explorer-centre')).toHaveTextContent(
      'Centred on db',
    );
    expect(screen.getByTestId('target-snapshot-id')).toHaveTextContent(
      sharedDatabase.snapshot.id,
    );
  });
});
