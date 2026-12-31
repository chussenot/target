import {
  registerMswTestHooks,
  renderInTestApp,
} from '@backstage/frontend-test-utils';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { setupServer } from 'msw/node';
import apiDossier from '../../__testUtils__/recorded/api-definitions/dossier-orders-openapi.json';
import apiTargets from '../../__testUtils__/recorded/api-definitions/targets.json';
import bridgeDossier from '../../__testUtils__/recorded/bridge/dossier-l1.json';
import bridgeTargets from '../../__testUtils__/recorded/bridge/targets.json';
import bridgeWhatIf from '../../__testUtils__/recorded/bridge/whatif-l1.json';
import passThrough from '../../__testUtils__/recorded/library-pass-through/targets.json';
import routeNotFound from '../../__testUtils__/recorded/problems/route-not-found.json';
import snapshotNotHeld from '../../__testUtils__/recorded/problems/snapshot-not-held.json';
import dbDossier from '../../__testUtils__/recorded/shared-database/dossier-db.json';
import sharedDatabase from '../../__testUtils__/recorded/shared-database/targets.json';
import { problem, replay, testApi, type Seen } from '../../__testUtils__/api';
import { explorerRouteRef, targetsRouteRef } from '../../routes';
import { TargetsView } from './TargetsView';

const render = (address = '/target/targets') =>
  renderInTestApp(<TargetsView />, {
    apis: [testApi()],
    mountedRoutes: {
      '/target/targets': targetsRouteRef,
      '/target/explorer': explorerRouteRef,
    },
    initialRouteEntries: [address],
  });

const params = (request: Seen) => Object.fromEntries(request.url.searchParams);
const pathOf = (request: Seen) => request.url.pathname.split('/v1')[1];
const table = () => screen.getByRole('grid', { name: 'Data table' });
const panel = () => screen.findByTestId('target-dossier-panel');

/** Selects a target as a user does: by its name in the table. */
const select = async (name: string) =>
  userEvent.click(await screen.findByRole('link', { name }));

describe('TargetsView, the dossier panel and the what-if', () => {
  // These tests are about the rest of the panel. The service they replay is one without the
  // proposal routes, as an older one is: the panel must be whole on it.
  const server = setupServer(
    replay('/proposal', () => problem(routeNotFound)),
    replay('/proposals', () => problem(routeNotFound)),
  );
  registerMswTestHooks(server);

  // Spec topology-visualization, "Dossier panel".
  describe('Dossier panel', () => {
    it('Dossier of an API with operations', async () => {
      const seen: Seen[] = [];
      server.use(
        replay('/targets', apiTargets, seen),
        replay('/dossier', apiDossier, seen),
      );
      await render();

      await select('orders-openapi');

      const dossier = within(await panel());
      expect(
        await dossier.findByRole('heading', { name: 'Dossier of orders-openapi' }),
      ).toBeInTheDocument();
      expect(params(seen[1])).toEqual({
        ref: 'api:default/orders-openapi',
        snapshot: apiTargets.snapshot.id,
      });
      // Its operations, as the definition declares them, listed and not ranked.
      const operations = dossier.getByRole('list', {
        name: 'Operations of api:default/orders-openapi',
      });
      expect(
        within(operations)
          .getAllByRole('listitem')
          .map(item => item.textContent),
      ).toEqual(
        apiDossier.surfaces.apis[0].operations.operations.map(
          operation => `${operation.method} ${operation.path}`,
        ),
      );
      expect(dossier.getByText('Operations: 4')).toBeInTheDocument();
      expect(dossier.getByText(/openapi definition, parsed/)).toBeInTheDocument();
      // Its consumers: this catalog declares none, and the panel says so.
      expect(dossier.getByText('Declared consumers: 0')).toBeInTheDocument();
      // Unknowns and confidence.
      const unknowns = within(dossier.getByTestId('target-dossier-unknowns'));
      expect(unknowns.getAllByRole('listitem')).toHaveLength(
        apiDossier.unknowns.length,
      );
      expect(unknowns.getByText(apiDossier.unknowns[0].text)).toBeInTheDocument();
      expect(dossier.getByTestId('target-dossier-confidence-level')).toHaveTextContent(
        `Confidence: ${apiDossier.confidence.level}`,
      );
      expect(dossier.getByText(apiDossier.confidence.meaning)).toBeInTheDocument();
    });

    it('From dossier to explorer', async () => {
      server.use(replay('/targets', sharedDatabase), replay('/dossier', dbDossier));
      await render();
      await select('db');

      const link = await within(await panel()).findByRole('link', {
        name: 'Open in the Topology Explorer',
      });

      const href = new URL(link.getAttribute('href')!, 'http://backstage.test');
      expect(href.pathname).toBe('/target/explorer');
      expect(href.searchParams.get('ref')).toBe('resource:default/db');
      expect(href.searchParams.get('snapshot')).toBe(sharedDatabase.snapshot.id);
    });

    it('opens from the address, and closing it leaves the table as it was', async () => {
      const seen: Seen[] = [];
      server.use(
        replay('/targets', sharedDatabase, seen),
        replay('/dossier', dbDossier, seen),
      );
      await render('/target/targets?ref=resource%3Adefault%2Fdb');

      const dossier = await panel();
      expect(
        await within(dossier).findByRole('heading', { name: 'Dossier of db' }),
      ).toHaveFocus();

      await userEvent.click(
        within(dossier).getByRole('button', { name: 'Close the dossier' }),
      );

      await waitFor(() =>
        expect(screen.queryByTestId('target-dossier-panel')).toBeNull(),
      );
      expect(within(table()).getAllByRole('row')).toHaveLength(11);
      // One request for the table and one for the dossier: closing asks for nothing.
      expect(seen.map(pathOf)).toEqual(['/targets', '/dossier']);
    });
  });

  // Spec topology-visualization, "Wording rules visible in the interface".
  describe('wording', () => {
    it('Blast radius label', async () => {
      server.use(replay('/targets', sharedDatabase), replay('/dossier', dbDossier));
      await render();

      await select('db');

      const dossier = within(await panel());
      const label = await dossier.findByTestId('target-dossier-label-potential-spof');
      expect(within(label).getByText('Potential SPOF')).toBeInTheDocument();
      expect(dossier.getByTestId('target-dossier-blast-radius')).toHaveTextContent(
        'Blast radius: 5 upper bound over declared dependencies',
      );
      expect(
        within(label).getByText(
          'Blast radius (upper bound over declared dependencies)',
        ),
      ).toBeInTheDocument();
      expect((await panel()).textContent).not.toMatch(/(?<!Potential )SPOF/);
    });

    it('Exclusions stated', async () => {
      server.use(replay('/targets', passThrough), replay('/dossier', dbDossier));

      await render('/target/targets?ref=resource%3Adefault%2Fdb');

      // The view with a dossier open still states what was excluded, beside the snapshot.
      await panel();
      const banner = screen.getByTestId('target-snapshot');
      expect(banner).toHaveTextContent(passThrough.snapshot.id);
      expect(passThrough.analysis.excludedCounts.library).toBe(3);
      expect(banner).toHaveTextContent(
        'Excluded from the dependency projection: library components (3).',
      );
    });
  });

  // Spec topology-visualization, "What-if from the selected target".
  describe('What-if from the selected target', () => {
    it('What-if on the bridge fixture', async () => {
      const seen: Seen[] = [];
      server.use(
        replay('/targets', bridgeTargets, seen),
        replay('/dossier', bridgeDossier, seen),
        replay('/whatif', bridgeWhatIf, seen),
      );
      await render();
      await select('l1');
      const dossier = within(await panel());
      const tableBefore = table().textContent;

      await userEvent.click(
        await dossier.findByRole('button', { name: 'Run the what-if' }),
      );

      const result = within(await dossier.findByTestId('target-whatif-result'));
      expect(params(seen.at(-1)!)).toEqual({
        remove: 'component:default/l1',
        snapshot: bridgeTargets.snapshot.id,
      });
      // The entities that lose a required dependency: before and after, and who.
      const lost = within(
        result.getByRole('table', {
          name: 'Entities that lose a required dependency',
        }),
      );
      expect(
        lost.getAllByRole('cell').map(cell => cell.textContent),
      ).toEqual(['0', '5']);
      expect(
        lost.getByRole('columnheader', {
          name: 'Count (upper bound over declared dependencies)',
        }),
      ).toBeInTheDocument();
      expect(
        within(
          result.getByRole('list', {
            name: 'Directly: they require something removed',
          }),
        )
          .getAllByRole('listitem')
          .map(item => item.textContent),
      ).toEqual(['component:default/l2', 'component:default/l6']);
      // By system and by owner; this catalog declares no domain.
      expect(
        within(result.getByRole('table', { name: 'Declared system' })).getByRole(
          'row',
          { name: 'system:default/left 5' },
        ),
      ).toBeInTheDocument();
      expect(
        within(result.getByRole('table', { name: 'Declared owner' })).getByRole(
          'row',
          { name: 'group:default/team-bridge 5' },
        ),
      ).toBeInTheDocument();
      expect(result.getByText('Declared domain:')).toBeInTheDocument();
      // More connected components after than before.
      const components = within(
        result.getByRole('table', { name: 'Connected components and cycles' }),
      ).getByRole('row', { name: /Connected components/ });
      const [before, after] = within(components)
        .getAllByRole('cell')
        .map(cell => Number(cell.textContent));
      expect([before, after]).toEqual([4, 5]);
      expect(after).toBeGreaterThan(before);
      // Nothing was modified: said in words, and seen in the table and the snapshot id.
      expect(result.getByTestId('target-whatif-unchanged')).toHaveTextContent(
        'Nothing was modified',
      );
      expect(table().textContent).toBe(tableBefore);
      expect(screen.getByTestId('target-snapshot-id')).toHaveTextContent(
        bridgeTargets.snapshot.id,
      );
      expect(seen.map(pathOf)).toEqual(['/targets', '/dossier', '/whatif']);
      expect(seen.every(request => request.method === 'GET')).toBe(true);
    });
  });

  // Spec topology-visualization, "One snapshot per view".
  describe('One snapshot per view', () => {
    it('Refresh while a view is open', async () => {
      // The table was loaded on snapshot A; the service has since refreshed to B, and
      // answers an unpinned request from B.
      const snapshotA = sharedDatabase.snapshot.id;
      const snapshotB = 'b'.repeat(64);
      const seen: Seen[] = [];
      server.use(
        replay('/targets', sharedDatabase, seen),
        replay(
          '/dossier',
          url =>
            url.searchParams.get('snapshot') === snapshotA
              ? dbDossier
              : { ...dbDossier, snapshot: { ...dbDossier.snapshot, id: snapshotB } },
          seen,
        ),
      );
      await render();

      await select('db');

      const dossier = within(await panel());
      expect(await dossier.findByTestId('target-dossier-snapshot')).toHaveTextContent(
        snapshotA,
      );
      expect(params(seen.at(-1)!).snapshot).toBe(snapshotA);
      expect(screen.getByTestId('target-snapshot-id')).toHaveTextContent(snapshotA);
      expect(document.body).not.toHaveTextContent(snapshotB);
    });

    it('Snapshot no longer held', async () => {
      let held = false;
      const seen: Seen[] = [];
      server.use(
        replay('/targets', sharedDatabase, seen),
        replay('/dossier', () => (held ? dbDossier : problem(snapshotNotHeld)), seen),
      );
      await render();

      await select('db');

      const notice = await within(await panel()).findByRole('alert');
      expect(notice).toHaveTextContent('The data was refreshed');
      // No section of a dossier is shown beside the notice.
      expect(screen.queryByTestId('target-dossier-impact')).toBeNull();

      held = true;
      await userEvent.click(
        within(notice).getByRole('button', {
          name: 'Reload on the current snapshot',
        }),
      );

      // The view starts again: the table first, without a snapshot, then the dossier on
      // the snapshot of that answer.
      expect(
        await within(await panel()).findByTestId('target-dossier-impact'),
      ).toBeInTheDocument();
      const [, , reloaded, dossier] = seen;
      expect(pathOf(reloaded)).toBe('/targets');
      expect(params(reloaded).snapshot).toBeUndefined();
      expect(params(dossier).snapshot).toBe(sharedDatabase.snapshot.id);
    });
  });
});
