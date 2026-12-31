import {
  registerMswTestHooks,
  renderInTestApp,
} from '@backstage/frontend-test-utils';
import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { HttpResponse } from 'msw';
import { setupServer } from 'msw/node';
import routeNotFound from '../../../__testUtils__/recorded/problems/route-not-found.json';
import snapshotNotHeld from '../../../__testUtils__/recorded/problems/snapshot-not-held.json';
import unauthorized from '../../../__testUtils__/recorded/problems/unauthorized.json';
import ledger from '../../../__testUtils__/recorded/proposal-rows/proposal-ledger.json';
import payApi from '../../../__testUtils__/recorded/proposal-rows/proposal-pay-api.json';
import hubDossier from '../../../__testUtils__/recorded/workload-hints/dossier-hub-selector.json';
import hubName from '../../../__testUtils__/recorded/workload-hints/proposal-hub-name.json';
import fanInHub from '../../../__testUtils__/recorded/workload-hints/proposal-hub-selector-fan-in-hub.json';
import hubSelector from '../../../__testUtils__/recorded/workload-hints/proposal-hub-selector.json';
import { problem, replay, testApi, type Seen } from '../../../__testUtils__/api';
import { withoutDirectory } from '../../../__testUtils__/stored';
import type { Label } from '../../../api';
import { ExperimentsSection } from './ExperimentsSection';

const hubYaml = readFileSync(
  join(
    __dirname,
    '../../../__testUtils__/recorded/workload-hints/proposal-hub-selector.yaml.txt',
  ),
  'utf8',
);
const HUB = 'component:default/hub-selector';
const SNAPSHOT = hubSelector.snapshot.id;
const HOW_TO = 'How to complete a draft, outside this page';

const render = (target: string, snapshot: string, onStale: () => void = () => {}) =>
  renderInTestApp(
    <ExperimentsSection
      target={target}
      labels={hubDossier.why.map(({ label }) => label as Label)}
      snapshot={snapshot}
      onStale={onStale}
    />,
    { apis: [testApi()] },
  );

const yamlAnswer = (text: string) =>
  new Response(text, { headers: { 'content-type': 'application/yaml' } });

/** The hub of `workload-hints` as the service answers it: by label, and as YAML when asked. */
const hubService = (seen: Seen[] = [], yaml: string = hubYaml) =>
  replay(
    '/proposal',
    url => {
      if (url.searchParams.get('format') === 'yaml') {
        return yamlAnswer(yaml);
      }
      return HttpResponse.json(
        url.searchParams.get('label') === 'fan-in-hub' ? fanInHub : hubSelector,
      );
    },
    seen,
  );

const params = (request: Seen) => Object.fromEntries(request.url.searchParams);
const section = () => screen.getByRole('region', { name: 'Experiments' });
const draft = async () => within(await screen.findByTestId('target-experiments-draft'));
const facts = async () =>
  within((await draft()).getByRole('table', { name: 'Facts and their sources' }));
const items = (list: HTMLElement) =>
  within(list)
    .getAllByRole('listitem')
    .map(item => item.textContent);
/** The cells of the row of one fact: its value, its source, and where that comes from. */
const fact = async (name: RegExp) =>
  within((await facts()).getByRole('row', { name }))
    .getAllByRole('cell')
    .map(cell => cell.textContent);

describe('ExperimentsSection', () => {
  // These tests are about the draft: the service has no proposals directory unless a test says so.
  const server = setupServer(withoutDirectory());
  registerMswTestHooks(server);

  // Spec topology-visualization, "Draft shown with the source of each fact".
  describe('Draft shown with the source of each fact', () => {
    it('Draft with declared hints', async () => {
      server.use(hubService());

      await render(HUB, SNAPSHOT);

      // The two hints, declared, each with the annotation it was read from.
      expect(await fact(/^Pod selector/)).toEqual([
        'app=hub-selector',
        'declared',
        expect.stringContaining(
          'backstage.io/kubernetes-label-selector: app=hub-selector',
        ),
      ]);
      expect(await fact(/^Namespace/)).toEqual([
        'shop',
        'declared',
        expect.stringContaining('backstage.io/kubernetes-namespace: shop'),
      ]);
      expect((await fact(/^Pod selector/))[2]).toContain(
        'backstage-kubernetes/label-selector',
      );
      // What no catalog holds, missing, each with its reason.
      for (const name of [
        /^Environment/,
        /^Kind of the workload/,
        /^Service account/,
        /^URL of the probe hub-selector/,
      ]) {
        const [value, source, evidence] = await fact(name);
        expect([value, source]).toEqual(['no value', 'missing']);
        expect(evidence).not.toBe('');
      }
      expect((await fact(/^URL of the probe/))[2]).toContain(
        'Declared path candidates: /health, /orders',
      );
      // And listed as what blocks an export: the declared ones are not.
      expect(
        items((await draft()).getByRole('list', { name: 'What blocks an export' })),
      ).toEqual([
        'Environment (workload.environment) is missing: a person must supply it.',
        'Kind of the workload (workload.kind) is missing: a person must supply it.',
        'Service account (workload.serviceAccount) is missing: a person must supply it.',
        'URL of the probe hub-selector (validation.probes[0].url) is missing: a person must supply it.',
      ]);
      // The age of the hints: the first ingest of the snapshot, beside them.
      const age = (await draft()).getByTestId('target-experiments-hints-age');
      expect(age).toHaveTextContent('first ingest of this snapshot');
      expect(age.querySelector('time')).toHaveAttribute(
        'datetime',
        hubSelector.snapshot.firstIngestedAt,
      );
    });

    it('shows the hypothesis, the fault and the probe as the API gives them', async () => {
      server.use(hubService());

      await render(HUB, SNAPSHOT);

      const { hypothesis, title, id } = hubSelector.data.proposal;
      const shown = await draft();
      for (const text of [title, id, hypothesis.statement, hypothesis.expectedBehaviour]) {
        expect(shown.getByText(text)).toBeInTheDocument();
      }
      expect(
        items(shown.getByRole('list', { name: 'Observations that would support it' })),
      ).toEqual(hypothesis.supportedBy);
      expect(
        items(shown.getByRole('list', { name: 'Observations that would contradict it' })),
      ).toEqual(hypothesis.contradictedBy);
      expect(
        shown.getByText(
          'pod-delete: one pod at each round, for 30 seconds, a round every 10 seconds',
        ),
      ).toBeInTheDocument();
      expect(
        shown.getByText(/^GET, expecting status 200, every 2 seconds/),
      ).toBeInTheDocument();
      // The blast radius the hypothesis repeats has its words beside it.
      expect(section().textContent).toMatch(
        /blast radius is 6, an upper bound over declared dependencies/,
      );
    });

    it('Inferred selector', async () => {
      server.use(replay('/proposal', hubName));

      await render('component:default/hub-name', hubName.snapshot.id);

      expect((await fact(/^Pod selector/)).slice(0, 2)).toEqual(['no value', 'inferred']);
      expect((await facts()).queryByText(/kubernetes-id=hub-name/)).toBeNull();
      // Apart from the facts: the guess, why, and that it blocks an export.
      const suggestion = (await draft()).getByRole('region', {
        name: 'Suggestions, not values',
      });
      expect(
        within(suggestion).getByText('backstage.io/kubernetes-id=hub-name'),
      ).toBeInTheDocument();
      expect(suggestion).toHaveTextContent(
        'The entity declares no selector and no id. Backstage then looks for the entity name.',
      );
      expect(suggestion).toHaveTextContent('A suggestion blocks an export');
      expect(
        items((await draft()).getByRole('list', { name: 'What blocks an export' })),
      ).toContain(
        'Pod selector (workload.selector) is inferred: a suggestion is not a value, a person must supply it.',
      );
    });

    it('draws no suggestion where the draft holds none', async () => {
      server.use(hubService());

      await render(HUB, SNAPSHOT);

      await draft();
      expect(screen.queryByRole('region', { name: 'Suggestions, not values' })).toBeNull();
    });

    it('Label chosen', async () => {
      const seen: Seen[] = [];
      server.use(hubService(seen));
      await render(HUB, SNAPSHOT);

      expect(
        (await draft()).getByRole('heading', {
          name: 'Draft proposal for the label Potential SPOF',
        }),
      ).toBeInTheDocument();
      // No label was asked: the API chose it.
      expect(seen.map(params)).toEqual([{ ref: HUB, snapshot: SNAPSHOT }]);

      await userEvent.click(
        (await draft()).getByRole('button', { name: 'Show the draft for Fan-in hub' }),
      );

      const heading = await screen.findByRole('heading', {
        name: 'Draft proposal for the label Fan-in hub',
      });
      expect(heading).toHaveFocus();
      expect(params(seen[1])).toEqual({
        ref: HUB,
        label: 'fan-in-hub',
        snapshot: SNAPSHOT,
      });
      expect(screen.getByText(fanInHub.data.proposal.id)).toBeInTheDocument();
      expect(
        screen.getByRole('button', { name: 'Show the draft for Potential SPOF' }),
      ).toBeInTheDocument();
    });
  });

  // Spec topology-visualization, "Refusal shown with its reason".
  describe('Refusal shown with its reason', () => {
    it.each([
      ['Multi-provider API', payApi],
      ['Resource without hints', ledger],
    ])('%s', async (_, answer) => {
      server.use(replay('/proposal', answer));

      await render(answer.data.targetRef, answer.snapshot.id);

      const refusal = await screen.findByTestId('target-experiments-refusal');
      expect(refusal).toHaveTextContent('No experiment is proposed for this target');
      expect(refusal).toHaveTextContent(answer.data.reason);
      expect(refusal).toHaveTextContent(answer.data.explanation);
      const cited = within(refusal).queryByRole('list', {
        name: 'Entities the reason cites',
      });
      expect(cited ? items(cited) : []).toEqual(answer.data.ids);
      // An answer: no error, no draft, nothing to copy.
      expect(screen.queryByRole('alert')).toBeNull();
      expect(screen.queryByTestId('target-experiments-draft')).toBeNull();
      expect(within(section()).queryAllByRole('button')).toEqual([]);
      expect(within(section()).queryAllByRole('link')).toEqual([]);
    });
  });

  // Spec topology-visualization, "YAML to copy and no editing".
  describe('YAML to copy and no editing', () => {
    it('Copy the draft', async () => {
      const user = userEvent.setup();
      const seen: Seen[] = [];
      server.use(hubService(seen));
      await render(HUB, SNAPSHOT);
      // Nothing is asked for before the user does.
      await draft();
      expect(seen).toHaveLength(1);

      await user.click(screen.getByRole('button', { name: 'Show the YAML' }));

      const source = await screen.findByLabelText('The draft as YAML');
      expect(source.textContent).toBe(hubYaml);
      expect(params(seen[1])).toEqual({
        ref: HUB,
        label: 'potential-spof',
        snapshot: SNAPSHOT,
        format: 'yaml',
      });
      const yaml = within(screen.getByTestId('target-experiments-yaml'));
      expect(yaml.getByRole('link', { name: HOW_TO })).toHaveAttribute(
        'href',
        expect.stringMatching(/\/how-to\/complete-a-draft-and-store-it\/$/),
      );
      // The snapshot is the one the proposal names. The recorded answer has no header.
      expect(yaml.getByTestId('target-experiments-yaml-snapshot')).toHaveTextContent(
        hubSelector.data.proposal.origin.snapshotId,
      );

      const written = jest.spyOn(navigator.clipboard, 'writeText');
      await user.click(yaml.getByRole('button', { name: 'Copy the YAML' }));

      expect(await yaml.findByText('Copied.')).toBeInTheDocument();
      expect(written.mock.calls).toEqual([[hubYaml]]);
      written.mockRestore();

      await user.click(yaml.getByRole('button', { name: 'Hide the YAML' }));
      expect(screen.queryByLabelText('The draft as YAML')).toBeNull();
    });

    it('says so when the browser does not allow the copy, and keeps the text', async () => {
      const user = userEvent.setup();
      server.use(hubService());
      await render(HUB, SNAPSHOT);
      await draft();
      await user.click(screen.getByRole('button', { name: 'Show the YAML' }));
      await screen.findByLabelText('The draft as YAML');
      const refused = jest
        .spyOn(navigator.clipboard, 'writeText')
        .mockRejectedValue(new Error('not allowed'));

      await user.click(screen.getByRole('button', { name: 'Copy the YAML' }));

      expect(
        await screen.findByText(
          'The browser did not allow the copy: select the text and copy it.',
        ),
      ).toHaveAttribute('role', 'status');
      expect(screen.getByLabelText('The draft as YAML').textContent).toBe(hubYaml);
      refused.mockRestore();
    });

    it.each([
      ['a draft', hubSelector],
      ['a draft with a suggestion', hubName],
      ['a refusal', payApi],
    ])('Nothing to fill in: %s', async (_, answer) => {
      server.use(
        replay('/proposal', url =>
          url.searchParams.get('format') === 'yaml' ? yamlAnswer(hubYaml) : answer,
        ),
      );
      await render(HUB, answer.snapshot.id);
      if (answer.data.outcome === 'draft') {
        await draft();
        await userEvent.click(screen.getByRole('button', { name: 'Show the YAML' }));
        await screen.findByLabelText('The draft as YAML');
      } else {
        await screen.findByTestId('target-experiments-refusal');
      }

      for (const role of [
        'textbox',
        'searchbox',
        'combobox',
        'listbox',
        'spinbutton',
        'checkbox',
        'radio',
        'switch',
        'slider',
      ]) {
        expect(within(section()).queryAllByRole(role)).toEqual([]);
      }
      expect(
        section().querySelectorAll('input, select, textarea, form, [contenteditable]'),
      ).toHaveLength(0);
    });
  });

  // The baseline rule "API text never rendered as HTML", for the texts of a draft.
  it('shows the markup of a draft as characters and makes no address a link', async () => {
    const markup = '<img src=x onerror=alert(1)>';
    const address = 'http://hub.shop.svc/health';
    const { data } = hubSelector;
    const { proposal } = data;
    const hostile = {
      ...hubSelector,
      data: {
        ...data,
        proposal: {
          ...proposal,
          title: markup,
          description: markup,
          hypothesis: { ...proposal.hypothesis, statement: markup },
          workload: { ...proposal.workload, selector: markup },
          validation: {
            ...proposal.validation,
            probes: [{ ...proposal.validation.probes[0], url: address }],
          },
        },
      },
    };
    const yaml = `title: ${markup}\n# [click](${address})\n`;
    server.use(
      replay('/proposal', url =>
        url.searchParams.get('format') === 'yaml' ? yamlAnswer(yaml) : hostile,
      ),
    );

    await render(HUB, SNAPSHOT);

    expect((await draft()).getAllByText(markup)).toHaveLength(4);
    expect((await fact(/^URL of the probe/))[0]).toBe(address);
    await userEvent.click(screen.getByRole('button', { name: 'Show the YAML' }));
    const source = await screen.findByLabelText('The draft as YAML');
    expect(source.textContent).toBe(yaml);
    expect(source.children).toHaveLength(0);
    expect(document.querySelector('img')).toBeNull();
    expect(document.querySelector('[onerror]')).toBeNull();
    expect(
      within(section())
        .getAllByRole('link')
        .map(link => link.textContent),
    ).toEqual([HOW_TO]);
  });

  describe('when no draft comes', () => {
    it('says a service without the route gives no proposal, and shows no error', async () => {
      server.use(replay('/proposal', () => problem(routeNotFound)));

      await render(HUB, SNAPSHOT);

      expect(await screen.findByTestId('target-experiments-absent')).toHaveTextContent(
        'This TARGET service gives no experiment proposal',
      );
      expect(screen.queryByRole('alert')).toBeNull();
      expect(within(section()).queryAllByRole('button')).toEqual([]);
    });

    it('keeps the error of any other failure in the section, with its retry', async () => {
      let allowed = false;
      server.use(
        replay('/proposal', () => (allowed ? hubSelector : problem(unauthorized))),
      );
      await render(HUB, SNAPSHOT);

      const alert = await within(section()).findByRole('alert');
      expect(alert).toHaveTextContent('Access was refused');

      allowed = true;
      await userEvent.click(within(alert).getByRole('button', { name: 'Retry' }));

      await draft();
      expect(screen.queryByRole('alert')).toBeNull();
    });

    it('starts the view again when the snapshot is no longer held', async () => {
      const onStale = jest.fn();
      server.use(replay('/proposal', () => problem(snapshotNotHeld)));
      await render(HUB, SNAPSHOT, onStale);

      await userEvent.click(
        await screen.findByRole('button', { name: 'Reload on the current snapshot' }),
      );

      expect(onStale).toHaveBeenCalledTimes(1);
    });
  });
});
