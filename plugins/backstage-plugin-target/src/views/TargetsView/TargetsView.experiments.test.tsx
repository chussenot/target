import {
  registerMswTestHooks,
  renderInTestApp,
} from '@backstage/frontend-test-utils';
import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { setupServer } from 'msw/node';
import payDossier from '../../__testUtils__/recorded/proposal-rows/dossier-pay-api.json';
import ledgerDossier from '../../__testUtils__/recorded/proposal-rows/dossier-ledger.json';
import ledger from '../../__testUtils__/recorded/proposal-rows/proposal-ledger.json';
import payApi from '../../__testUtils__/recorded/proposal-rows/proposal-pay-api.json';
import proposalRows from '../../__testUtils__/recorded/proposal-rows/targets.json';
import hubDossier from '../../__testUtils__/recorded/workload-hints/dossier-hub-selector.json';
import hubSelector from '../../__testUtils__/recorded/workload-hints/proposal-hub-selector.json';
import workloadHints from '../../__testUtils__/recorded/workload-hints/targets.json';
import { replay, testApi, type Seen } from '../../__testUtils__/api';
import { explorerRouteRef, targetsRouteRef } from '../../routes';
import { TargetsView } from './TargetsView';

const render = () =>
  renderInTestApp(<TargetsView />, {
    apis: [testApi()],
    mountedRoutes: {
      '/target/targets': targetsRouteRef,
      '/target/explorer': explorerRouteRef,
    },
    initialRouteEntries: ['/target/targets'],
  });

const params = (request: Seen) => Object.fromEntries(request.url.searchParams);
const panel = async () => within(await screen.findByTestId('target-dossier-panel'));

/** Selects a target as a user does: by its name in the table. */
const select = async (name: string) =>
  userEvent.click(await screen.findByRole('link', { name }));

describe('TargetsView, the experiments of the selected target', () => {
  const server = setupServer();
  registerMswTestHooks(server);

  // Spec topology-visualization, "Experiments section in the dossier panel".
  describe('Experiments section in the dossier panel', () => {
    // The stored proposals of the target and their results come with their own requirement.
    it('Section for a labelled hub', async () => {
      server.use(
        replay('/targets', workloadHints),
        replay('/dossier', hubDossier),
        replay('/proposal', hubSelector),
      );
      await render();

      await select('hub-selector');

      const dossier = await panel();
      expect(await dossier.findByTestId('target-experiments-draft')).toBeInTheDocument();
      // The dossier as before, section by section, and the experiments last.
      expect(
        dossier
          .getAllByRole('heading', { level: 3 })
          .map(heading => heading.textContent),
      ).toEqual([
        'Labels and their evidence',
        'Impact: what requires this target',
        'Exposure: what this target requires',
        'Surfaces to probe',
        'Investigation questions',
        'Unknowns',
        'Confidence',
        'What-if: the declared graph without this target',
        'Experiments',
      ]);
      expect(document.body.textContent).not.toMatch(/(?<!Potential )SPOF/);
    });

    it('Same snapshot as the table', async () => {
      // The table was loaded on snapshot A; the service has since refreshed to B, and
      // answers an unpinned request from B.
      const snapshotA = workloadHints.snapshot.id;
      const snapshotB = 'b'.repeat(64);
      const seen: Seen[] = [];
      server.use(
        replay('/targets', workloadHints),
        replay('/dossier', hubDossier),
        replay(
          '/proposal',
          url =>
            url.searchParams.get('snapshot') === snapshotA
              ? hubSelector
              : { ...hubSelector, snapshot: { ...hubSelector.snapshot, id: snapshotB } },
          seen,
        ),
      );
      await render();

      await select('hub-selector');

      await (await panel()).findByTestId('target-experiments-draft');
      expect(seen.map(params)).toEqual([
        { ref: 'component:default/hub-selector', snapshot: snapshotA },
      ]);
      expect(document.body).not.toHaveTextContent(snapshotB);
    });
  });

  // Spec topology-visualization, "Refusal shown with its reason".
  describe('Refusal shown with its reason', () => {
    it('Multi-provider API', async () => {
      server.use(
        replay('/targets', proposalRows),
        replay('/dossier', payDossier),
        replay('/proposal', payApi),
      );
      await render();

      await select('pay-api');

      const refusal = await (await panel()).findByTestId('target-experiments-refusal');
      expect(refusal).toHaveTextContent('No experiment is proposed for this target');
      expect(refusal).toHaveTextContent('multi-provider-api');
      expect(
        within(refusal)
          .getAllByRole('listitem')
          .map(item => item.textContent),
      ).toEqual(['component:default/pay-a', 'component:default/pay-b']);
      expect(screen.queryByRole('alert')).toBeNull();
    });

    it('Resource without hints', async () => {
      server.use(
        replay('/targets', proposalRows),
        replay('/dossier', ledgerDossier),
        replay('/proposal', ledger),
      );
      await render();

      await select('ledger');

      expect(
        await (await panel()).findByTestId('target-experiments-refusal'),
      ).toHaveTextContent('resource-without-hints');
      expect(screen.queryByTestId('target-experiments-draft')).toBeNull();
    });
  });
});
