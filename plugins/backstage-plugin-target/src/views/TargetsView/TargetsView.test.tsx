import {
  registerMswTestHooks,
  renderInTestApp,
} from '@backstage/frontend-test-utils';
import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { HttpResponse } from 'msw';
import { setupServer } from 'msw/node';
import noSnapshot from '../../__testUtils__/recorded/problems/no-snapshot.json';
import unauthorized from '../../__testUtils__/recorded/problems/unauthorized.json';
import sharedDatabase from '../../__testUtils__/recorded/shared-database/targets.json';
import { problem, replay, testApi, type Seen } from '../../__testUtils__/api';
import { explorerRouteRef } from '../../routes';
import { TargetsView } from './TargetsView';

const render = () =>
  renderInTestApp(<TargetsView />, {
    apis: [testApi()],
    mountedRoutes: { '/target/explorer': explorerRouteRef },
  });

describe('TargetsView', () => {
  const server = setupServer();
  registerMswTestHooks(server);

  it('lists the targets of the snapshot and says which snapshot', async () => {
    const seen: Seen[] = [];
    server.use(replay('/targets', sharedDatabase, seen));

    await render();

    const row = (await screen.findByText('db')).closest('tr')!;
    expect(within(row).getByText('resource')).toBeInTheDocument();
    expect(within(row).getByText('5')).toBeInTheDocument();
    expect(
      within(row).getByText('upper bound over declared dependencies'),
    ).toBeInTheDocument();
    expect(screen.getByTestId('target-snapshot-id')).toHaveTextContent(
      sharedDatabase.snapshot.id,
    );
    expect(seen.map(request => request.method)).toEqual(['GET']);
  });

  it('links a target to the Topology Explorer, on the same snapshot', async () => {
    server.use(replay('/targets', sharedDatabase));

    await render();

    const link = await screen.findByRole('link', { name: 'db' });
    const href = new URL(link.getAttribute('href')!, 'http://backstage.test');
    expect(href.pathname).toBe('/target/explorer');
    expect(href.searchParams.get('ref')).toBe('resource:default/db');
    expect(href.searchParams.get('snapshot')).toBe(sharedDatabase.snapshot.id);
  });

  // Spec topology-visualization, "API text never rendered as HTML".
  it('Markup in an entity title', async () => {
    const [first, ...rest] = sharedDatabase.data.targets;
    server.use(
      replay('/targets', {
        ...sharedDatabase,
        data: {
          ...sharedDatabase.data,
          targets: [{ ...first, title: '<img src=x onerror=alert(1)>' }, ...rest],
        },
      }),
    );

    const { container } = await render();

    expect(
      await screen.findByText('<img src=x onerror=alert(1)>'),
    ).toBeInTheDocument();
    expect(container.querySelector('img')).toBeNull();
  });

  // Spec topology-visualization, "Behaviour when the API is unavailable or unauthorized".
  it('Service down', async () => {
    server.use(replay('/targets', () => HttpResponse.error()));

    await render();

    expect(await screen.findByRole('alert')).toHaveTextContent(
      'TARGET is unavailable',
    );
    expect(screen.getByRole('button', { name: 'Retry' })).toBeInTheDocument();
    expect(screen.queryByRole('grid')).toBeNull();
    expect(screen.getByTestId('target-targets-view')).toBeInTheDocument();
  });

  it('says TARGET is unavailable while no snapshot is loaded yet', async () => {
    server.use(replay('/targets', () => problem(noSnapshot)));

    await render();

    const alert = await screen.findByRole('alert');
    expect(alert).toHaveTextContent('TARGET is unavailable');
    expect(alert).toHaveTextContent('No snapshot is loaded yet');
    expect(screen.queryByRole('grid')).toBeNull();
  });

  it('says access was refused for a 401', async () => {
    server.use(replay('/targets', () => problem(unauthorized)));

    await render();

    expect(await screen.findByRole('alert')).toHaveTextContent(
      'Access was refused',
    );
    expect(screen.queryByRole('grid')).toBeNull();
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

    expect(await screen.findByText('db')).toBeInTheDocument();
    expect(screen.queryByRole('alert')).toBeNull();
  });
});
