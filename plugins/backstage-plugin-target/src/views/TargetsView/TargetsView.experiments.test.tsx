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
import {
  COMPLETE,
  storedHub,
  storedService,
  withoutDirectory,
} from '../../__testUtils__/stored';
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
  const server = setupServer(...storedService());
  registerMswTestHooks(server);

  // Spec topology-visualization, "Experiments section in the dossier panel".
  describe('Experiments section in the dossier panel', () => {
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
      expect(
        await dossier.findByRole('group', { name: `Stored proposal ${COMPLETE}` }),
      ).toBeInTheDocument();
      expect(
        await dossier.findAllByRole('group', { name: /^Result of one run/ }),
      ).toHaveLength(2);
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
      const stored: Seen[] = [];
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
        replay('/proposals', storedHub, stored),
      );
      await render();

      await select('hub-selector');

      await (await panel()).findByTestId('target-experiments-draft');
      expect(seen.map(params)).toEqual([
        { ref: 'component:default/hub-selector', snapshot: snapshotA },
      ]);
      await (await panel()).findByRole('group', { name: `Stored proposal ${COMPLETE}` });
      expect(stored.map(params)).toEqual([
        { ref: 'component:default/hub-selector', snapshot: snapshotA },
      ]);
      expect(document.body).not.toHaveTextContent(snapshotB);
    });
  });

  // Spec topology-visualization, "Results beside the labels".
  describe('Results beside the labels', () => {
    /** The table and the labels of the panel, as they are drawn, once the section is whole. */
    const drawn = async (hasResults: boolean) => {
      server.use(
        replay('/targets', workloadHints),
        replay('/dossier', hubDossier),
        replay('/proposal', hubSelector),
        ...(hasResults ? storedService() : [withoutDirectory()]),
      );
      const view = await render();
      await select('hub-selector');
      const dossier = await panel();
      await dossier.findByTestId('target-experiments-draft');
      if (hasResults) {
        await dossier.findAllByRole('group', { name: /^Result of one run/ });
      } else {
        await dossier.findByText(/^No proposals directory is configured/);
      }
      const labels = dossier
        .getByRole('heading', { name: 'Labels and their evidence' })
        .closest('section')!;
      const seen = {
        rows: screen
          .getAllByRole('row')
          .filter(row => row.closest('[role="grid"]'))
          .map(row => row.textContent),
        labels: labels.textContent,
      };
      view.unmount();
      return seen;
    };

    // The whole view is slow to draw: once with results and once without, for both tests.
    let withResults: Awaited<ReturnType<typeof drawn>>;
    let without: Awaited<ReturnType<typeof drawn>>;
    beforeAll(async () => {
      withResults = await drawn(true);
    });
    beforeAll(async () => {
      without = await drawn(false);
    });

    it('Supporting result', () => {
      const { rows, labels } = withResults;

      expect(labels).toMatch(/Potential SPOF/);
      expect(labels).not.toMatch(/supports|contradicts|inconclusive/);
      const row = rows.find(text => text?.includes('hub-selector'));
      expect(row).toMatch(/Potential SPOF/);
      expect(row).not.toMatch(/supports|contradicts|inconclusive/);
      expect(labels).toBe(without.labels);
    });

    it('Table untouched', () => {
      expect(withResults.rows.length).toBeGreaterThan(1);
      expect(withResults.rows).toEqual(without.rows);
    });
  });

  // Spec topology-visualization, "Label, proposal, package and result drawn as four things".
  it('Four headings', async () => {
    server.use(
      replay('/targets', workloadHints),
      replay('/dossier', hubDossier),
      replay('/proposal', hubSelector),
    );
    await render();
    await select('hub-selector');
    const dossier = await panel();
    await dossier.findAllByRole('group', { name: /^Result of one run/ });

    const headings = [
      'Labels and their evidence',
      `Stored proposal ${COMPLETE}`,
      `Litmus package of ${COMPLETE}`,
      `Result of one run of ${COMPLETE}, made for this version of the proposal`,
    ].map(name => dossier.getByRole('heading', { name }));
    const blocks = headings.map(heading => heading.closest('section, [role="group"]')!);
    // Four blocks, none inside another.
    for (const block of blocks) {
      expect(blocks.filter(other => other.contains(block))).toEqual([block]);
    }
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
