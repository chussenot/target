import {
  registerMswTestHooks,
  renderInTestApp,
} from '@backstage/frontend-test-utils';
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { setupServer } from 'msw/node';
import noDirectory from '../../../__testUtils__/recorded/no-directory/proposals.json';
import notStored from '../../../__testUtils__/recorded/problems/proposal-not-stored.json';
import routeNotFound from '../../../__testUtils__/recorded/problems/route-not-found.json';
import snapshotNotHeld from '../../../__testUtils__/recorded/problems/snapshot-not-held.json';
import unauthorized from '../../../__testUtils__/recorded/problems/unauthorized.json';
import payApi from '../../../__testUtils__/recorded/proposal-rows/proposal-pay-api.json';
import changed from '../../../__testUtils__/recorded/stored-changed/proposals-hub-selector.json';
import changedResults from '../../../__testUtils__/recorded/stored-changed/results-complete.json';
import duplicate from '../../../__testUtils__/recorded/stored-duplicate/proposals-hub-selector.json';
import markupPackage from '../../../__testUtils__/recorded/stored-markup/package.json';
import markup from '../../../__testUtils__/recorded/stored-markup/proposals-hub-selector.json';
import packageIncomplete from '../../../__testUtils__/recorded/stored/package-incomplete.json';
import hubBoth from '../../../__testUtils__/recorded/stored/proposals-hub-both.json';
import hubDossier from '../../../__testUtils__/recorded/workload-hints/dossier-hub-selector.json';
import hubSelector from '../../../__testUtils__/recorded/workload-hints/proposal-hub-selector.json';
import { problem, replay, testApi, type Seen } from '../../../__testUtils__/api';
import {
  COMPLETE,
  packageComplete,
  packageRefused,
  resultsComplete,
  storedHub,
  storedService,
  storedYaml,
} from '../../../__testUtils__/stored';
import type { Label, ResultsResponse } from '../../../api';
import { ExperimentsSection } from './ExperimentsSection';

const markupYaml = readFileSync(
  join(__dirname, '../../../__testUtils__/recorded/stored-markup/proposal.yaml.txt'),
  'utf8',
);
const HUB = 'component:default/hub-selector';
const SNAPSHOT = hubSelector.snapshot.id;
const ENGINE = 'manifests/chaosengine.yaml';

/** The draft of the hub, and the YAML of the proposal stored under an id. */
const proposalRoute = (yaml: string, seen: Seen[] = []) =>
  replay(
    '/proposal',
    url =>
      url.searchParams.has('id')
        ? new Response(yaml, { headers: { 'content-type': 'application/yaml' } })
        : hubSelector,
    seen,
  );

const render = (onStale: () => void = () => {}) =>
  renderInTestApp(
    <ExperimentsSection
      target={HUB}
      labels={hubDossier.why.map(({ label }) => label as Label)}
      snapshot={SNAPSHOT}
      onStale={onStale}
    />,
    { apis: [testApi()] },
  );

const params = (request: Seen) => Object.fromEntries(request.url.searchParams);
const section = () => screen.getByRole('region', { name: 'Experiments' });
const proposal = (id = COMPLETE) =>
  screen.findByRole('group', { name: `Stored proposal ${id}` });
const packageOf = (id = COMPLETE) =>
  screen.findByRole('group', { name: `Litmus package of ${id}` });
const results = (id = COMPLETE) =>
  screen.findAllByRole('group', { name: new RegExp(`^Result of one run of ${id}`) });
const items = (list: HTMLElement) =>
  within(list)
    .getAllByRole('listitem')
    .map(item => item.textContent);
const openPackage = async (id = COMPLETE) => {
  await userEvent.click(
    await screen.findByRole('button', { name: `Show the package of ${id}` }),
  );
  return packageOf(id);
};

describe('the stored proposals of a target', () => {
  const server = setupServer(proposalRoute(storedYaml));
  registerMswTestHooks(server);

  // Spec topology-visualization, "Stored proposals with their three facts".
  describe('Stored proposals with their three facts', () => {
    it('Complete proposal with results', async () => {
      const seen: Seen[] = [];
      server.use(...storedService({}, seen));

      await render();

      const block = within(await proposal());
      expect(block.getByText(storedHub.data.proposals[0].title)).toBeInTheDocument();
      expect(block.getByText('complete.yaml')).toBeInTheDocument();
      // The start of the digest: the twelve characters the engine of a package is named with.
      expect(block.getByText('8d8cabb09eef')).toBeInTheDocument();
      // Three facts, each under a heading of its own.
      expect(
        block.getAllByRole('heading', { level: 6 }).map(heading => heading.textContent),
      ).toEqual(['Completeness', 'Origin', 'Results']);
      const fact = (name: string) =>
        block.getByRole('heading', { name }).parentElement as HTMLElement;
      expect(fact('Completeness')).toHaveTextContent('completeness: complete');
      expect(fact('Origin')).toHaveTextContent('origin: current');
      expect(fact('Origin')).toHaveTextContent('Workload hints are not compared');
      expect(fact('Results')).toHaveTextContent('results: 2');
      expect(fact('Results')).toHaveTextContent(
        '1 for this version of the proposal, 1 for another version',
      );
      expect(await results()).toHaveLength(2);
      // The two lists: the proposals on the snapshot of the view, the results by the id.
      expect(seen.map(params)).toEqual([
        { ref: HUB, snapshot: SNAPSHOT },
        { proposal: COMPLETE },
      ]);
    });

    it('Origin changed', async () => {
      server.use(...storedService({ proposals: changed, results: changedResults }));

      await render();

      const [entry] = changed.data.proposals;
      const block = within(await proposal(entry.id));
      const origin = block.getByRole('heading', { name: 'Origin' })
        .parentElement as HTMLElement;
      expect(origin).toHaveTextContent('origin: changed');
      expect(
        items(within(origin).getByRole('list', { name: 'Differences of the origin' })),
      ).toEqual([
        '`origin.evidence.population` is `19` in the proposal and `18` now',
      ]);
      // Risk R60: this very recording changed for a component that left the catalog.
      expect(origin).toHaveTextContent(
        'A rank or a population can change alone, for an entity added or removed anywhere in the catalog.',
      );
      expect(origin).toHaveTextContent('Workload hints are not compared');
      expect(section()).not.toHaveTextContent(/drift/i);
      // The other proposal of the directory keeps its own origin.
      expect(await proposal(COMPLETE)).toHaveTextContent('origin: current');
    });

    it('lists what is left for a person, and offers no package of an incomplete proposal', async () => {
      server.use(...storedService({ proposals: changed, results: changedResults }));

      await render();

      const [entry] = changed.data.proposals;
      const block = within(await proposal(entry.id));
      expect(
        items(block.getByRole('list', { name: 'What is left for a person' })),
      ).toEqual(entry.completeness.reasons.map(({ message }) => message));
      expect(await proposal(entry.id)).toHaveTextContent('completeness: incomplete');
      expect(await proposal(entry.id)).toHaveTextContent('results: none');
      expect(
        screen.queryByRole('button', { name: `Show the package of ${entry.id}` }),
      ).toBeNull();
    });

    it.each([
      ['gone', 'The snapshot of this view does not hold the target of this proposal.'],
      ['unknown', 'No snapshot was there to compare with.'],
    ])('says in words that an origin is %s', async (outcome, words) => {
      const [entry] = storedHub.data.proposals;
      server.use(
        ...storedService({
          proposals: {
            ...storedHub,
            data: {
              ...storedHub.data,
              proposals: [{ ...entry, origin: { ...entry.origin, outcome } }],
            },
          },
        }),
      );

      await render();

      expect(await proposal()).toHaveTextContent(`origin: ${outcome}`);
      expect(await proposal()).toHaveTextContent(words);
    });

    it('No directory', async () => {
      server.use(...storedService({ proposals: noDirectory }));

      await render();

      expect(await screen.findByTestId('target-experiments-draft')).toBeInTheDocument();
      expect(await screen.findByText(noDirectory.data.noDirectory)).toBeInTheDocument();
      expect(screen.queryByText(/^No stored proposal names this target/)).toBeNull();
      expect(screen.queryByRole('alert')).toBeNull();
    });

    it('names a file that was not read, with its reason, and says no proposal is there', async () => {
      server.use(...storedService({ proposals: hubBoth }));

      await render();

      expect(
        await screen.findByText('No stored proposal names this target as its origin.'),
      ).toBeInTheDocument();
      expect(items(screen.getByRole('list', { name: 'Files not read' }))).toEqual([
        'broken.yaml: the document cannot be read: not valid YAML, at line 4 column 6',
      ]);
      expect(screen.queryByRole('alert')).toBeNull();
    });

    it('names the files that have one id, and the results that are then of no proposal', async () => {
      server.use(...storedService({ proposals: duplicate }));

      await render();

      expect(
        items(await screen.findByRole('list', { name: 'Ids that several files have' })),
      ).toEqual([`${COMPLETE}: complete-retitled.yaml, complete.yaml`]);
      expect(
        items(screen.getByRole('list', { name: 'Results whose proposal is not listed' })),
      ).toEqual(duplicate.data.resultsWithoutProposal.map(({ file }) => file));
      expect(screen.queryByRole('group')).toBeNull();
      expect(screen.queryByRole('alert')).toBeNull();
    });

    it('shows the stored proposals of a target that gets no draft', async () => {
      server.use(replay('/proposal', payApi), ...storedService());

      await render();

      expect(await screen.findByTestId('target-experiments-refusal')).toBeInTheDocument();
      expect(await proposal()).toBeInTheDocument();
    });
  });

  // Spec topology-visualization, "YAML to copy and no editing", for a stored proposal.
  it('copies the YAML of a stored proposal as the API gives it', async () => {
    const user = userEvent.setup();
    const seen: Seen[] = [];
    server.use(proposalRoute(storedYaml, seen), ...storedService());
    await render();
    const block = within(await proposal());

    await user.click(
      block.getByRole('button', { name: `Show the YAML of ${COMPLETE}` }),
    );

    const source = await block.findByLabelText(`The stored proposal ${COMPLETE} as YAML`);
    expect(source.textContent).toBe(storedYaml);
    expect(seen.map(params)).toContainEqual({
      id: COMPLETE,
      snapshot: SNAPSHOT,
      format: 'yaml',
    });
    // The snapshot the proposal names, not the one of the view.
    expect(block.getByTestId('target-experiments-yaml-snapshot')).toHaveTextContent(
      storedHub.data.proposals[0].origin.proposalSnapshotId,
    );
    const written = jest.spyOn(navigator.clipboard, 'writeText');
    await user.click(
      block.getByRole('button', { name: `Copy the YAML of ${COMPLETE}` }),
    );
    expect(await block.findByText('Copied.')).toBeInTheDocument();
    expect(written.mock.calls).toEqual([[storedYaml]]);
    written.mockRestore();
  });

  // Spec topology-visualization, "Results beside the labels".
  describe('Results beside the labels', () => {
    it('Supporting result', async () => {
      server.use(...storedService());

      await render();

      const [supporting] = await results();
      const { result } = resultsComplete.data.results[0];
      expect(supporting).toHaveTextContent(
        'The result supports the hypothesis, observed once in `kind-test`.',
      );
      expect(supporting).toHaveTextContent('Readingsupports');
      expect(
        items(
          within(supporting).getByRole('list', {
            name: 'Why it reads so, with its limits',
          }),
        ),
      ).toEqual(result.explanation);
      expect(supporting).toHaveTextContent('Verdict, as Litmus gave itPass');
      expect(supporting).toHaveTextContent('Time of the runnot known');
      expect(supporting).toHaveTextContent('made for this version of the proposal');
      expect(
        within(within(supporting).getByRole('table', { name: 'Probes of the run' }))
          .getAllByRole('row')
          .slice(1)
          .map(row => [...row.children].map(({ textContent }) => textContent)),
      ).toEqual([
        ['pre-hub-selector', 'precondition', 'Passed'],
        ['hyp-hub-selector', 'hypothesis', 'Passed'],
      ]);
      expect(section()).toHaveTextContent(
        'A result is what one run gave, once, in one environment. It changes no label and no rank.',
      );
    });

    it('Workload Litmus says it selected', async () => {
      const older: ResultsResponse = structuredClone(resultsComplete) as ResultsResponse;
      delete older.data.results[1].result.workloads;
      server.use(...storedService({ results: older }));

      await render();

      const [first, second] = await results();
      expect(first).toHaveTextContent(
        'Workloads Litmus says it selecteddeployment hub-selector',
      );
      expect(first).toHaveTextContent(
        'A person has to check that the workloads Litmus says it selected are the one of the proposal',
      );
      // A file written before the workloads were kept.
      expect(second).toHaveTextContent('Workloads Litmus says it selectednone named');
    });

    it('Result of another version', async () => {
      server.use(...storedService());

      await render();

      const [, other] = await results();
      expect(other).toHaveAccessibleName(
        `Result of one run of ${COMPLETE}, made for another version of the proposal`,
      );
      expect(other).toHaveTextContent('5dbba65157f5');
      expect(other).toHaveTextContent('The result contradicts the hypothesis');
      // The limit of such a reading, in the words of the file.
      expect(other).toHaveTextContent(
        'The ChaosResult does not show whether the hypothesis probe failed before or after the first deletion.',
      );
    });

    it('shows an inconclusive result, with the time its engine gave', async () => {
      server.use(...storedService({ proposals: changed, results: changedResults }));

      await render();

      const [result] = await results();
      expect(result).toHaveTextContent('The result is inconclusive for the hypothesis');
      expect(result).toHaveTextContent(
        'Time of the run2026-12-30T21:45:22Z, read from the ChaosEngine',
      );
    });
  });

  // Spec topology-visualization, "Package preview and download".
  describe('Package preview and download', () => {
    it('Preview of the complete proposal', async () => {
      const seen: Seen[] = [];
      server.use(...storedService({}, seen));
      await render();
      await proposal();
      // Nothing is asked for before the user does.
      expect(seen.map(({ url }) => url.pathname)).not.toContainEqual(
        expect.stringMatching(/package$/),
      );

      const block = await openPackage();

      const { files } = packageComplete.data;
      expect(files.map(({ path }) => path)).toEqual([
        'README.md',
        ENGINE,
        'manifests/chaosexperiment-pod-delete.yaml',
        'package.json',
      ]);
      for (const { path, sha256, text } of files) {
        const shown = await within(block).findByLabelText(`${path}, as text`);
        expect(shown.textContent).toBe(text);
        expect(shown.children).toHaveLength(0);
        expect(within(block).getByText(sha256)).toBeInTheDocument();
      }
      expect(within(block).getByLabelText(`${ENGINE}, as text`)).toHaveTextContent(
        'engineState: stop',
      );
      // Beside them, in the words of the README of the package.
      const optIn =
        'Litmus 3.33.0 has no opt-in of the workload: any pod the selector matches, in a namespace where the service account may delete pods, can be deleted.';
      expect(files[0].text).toContain(optIn);
      expect(within(block).getByText(optIn)).toBeInTheDocument();
      expect(block).toHaveTextContent('The engine is stopped');
      expect(params(seen[seen.length - 1])).toEqual({ id: COMPLETE });
    });

    it('Download of a file', async () => {
      const seen: Seen[] = [];
      server.use(...storedService({}, seen));
      const blobs: Blob[] = [];
      const saved: { name: string; address: string }[] = [];
      const revoked: string[] = [];
      // jsdom holds neither the addresses of blobs nor a download.
      Object.assign(URL, {
        createObjectURL: (blob: Blob) => `blob:test/${blobs.push(blob)}`,
        revokeObjectURL: (address: string) => revoked.push(address),
      });
      const click = jest
        .spyOn(HTMLAnchorElement.prototype, 'click')
        .mockImplementation(function save(this: HTMLAnchorElement) {
          saved.push({ name: this.download, address: this.href });
        });
      await render();
      const block = within(await openPackage());

      await userEvent.click(
        await block.findByRole('button', { name: `Download ${ENGINE}` }),
      );

      expect(saved).toEqual([{ name: 'chaosengine.yaml', address: 'blob:test/1' }]);
      expect(revoked).toEqual(['blob:test/1']);
      const bytes = await blobs[0].arrayBuffer();
      const file = packageComplete.data.files.find(({ path }) => path === ENGINE)!;
      expect(Buffer.from(bytes).equals(Buffer.from(file.text, 'utf8'))).toBe(true);
      // The hash the API gives beside the text is the one of the file that is saved.
      expect(createHash('sha256').update(Buffer.from(bytes)).digest('hex')).toBe(
        file.sha256,
      );
      // One request, by GET, for the preview and the file; and no address in the page.
      const packages = seen.filter(({ url }) => url.pathname.endsWith('/package'));
      expect(packages.map(({ method }) => method)).toEqual(['GET']);
      expect(document.querySelector('a[download], a[href^="blob:"]')).toBeNull();
      for (const link of document.querySelectorAll('a')) {
        expect(link.href).not.toMatch(/api\/(proxy|v1)|token/i);
      }
      click.mockRestore();
    });

    it.each([
      ['Package refused', packageRefused],
      ['Package refused since the file became incomplete', packageIncomplete],
    ])('%s', async (_, refused) => {
      server.use(...storedService({ package: refused }));
      await render();

      const block = await openPackage();

      expect(
        await within(block).findByText('No package is given for this proposal'),
      ).toBeInTheDocument();
      expect(within(block).getByText(refused.data.reason)).toBeInTheDocument();
      expect(within(block).getByText(refused.data.explanation)).toBeInTheDocument();
      expect(
        items(within(block).getByRole('list', { name: 'Fields the reason concerns' })),
      ).toEqual(refused.data.reasons.map(({ field }) => field));
      // An answer: no error, no file, nothing to save.
      expect(screen.queryByRole('alert')).toBeNull();
      expect(block.querySelector('pre')).toBeNull();
      expect(within(block).queryByRole('button', { name: /Download/ })).toBeNull();
    });

    it('hides the package again', async () => {
      server.use(...storedService());
      await render();
      const block = await openPackage();
      await within(block).findByLabelText('README.md, as text');

      await userEvent.click(
        within(block).getByRole('button', { name: `Hide the package of ${COMPLETE}` }),
      );

      expect(block.querySelector('pre')).toBeNull();
    });
  });

  // Spec topology-visualization, "Label, proposal, package and result drawn as four things".
  // The labels have a heading of their own in the dossier: TargetsView.experiments.test.tsx.
  it('Four headings', async () => {
    server.use(...storedService());
    await render();
    await within(await openPackage()).findByLabelText('README.md, as text');

    const blocks = [await proposal(), await packageOf(), ...(await results())];
    for (const block of blocks) {
      // One heading, which names what the block is, and names it for a screen reader.
      const heading = within(block).getByRole('heading', { level: 5 });
      expect(block).toHaveAccessibleName(heading.textContent!);
      expect(blocks.filter(other => other !== block && other.contains(block))).toEqual([]);
      const text = block.textContent ?? '';
      const label = /Potential SPOF|Fan-in hub|potential-spof|fan-in-hub/.test(text);
      const reading = /supports|contradicts|inconclusive/.test(text);
      expect(label && reading).toBe(false);
    }
  });

  // Spec topology-visualization, "Proposal text never rendered as HTML".
  it('Markup in a stored proposal', async () => {
    const link = '[here](javascript:alert(1))';
    const [readme, ...others] = markupPackage.data.files;
    const [result] = resultsComplete.data.results;
    const hostile = '<b onclick=alert(1)>text</b>';
    server.use(
      proposalRoute(markupYaml),
      ...storedService({
        proposals: {
          ...markup,
          data: {
            ...markup.data,
            proposals: [
              { ...markup.data.proposals[0], file: hostile, results: storedHub.data.proposals[0].results },
            ],
            unread: [{ file: hostile, reasons: [{ field: '', message: hostile }] }],
          },
        },
        package: {
          ...markupPackage,
          data: {
            ...markupPackage.data,
            files: [{ ...readme, text: `${readme.text}\n${link}\n` }, ...others],
          },
        },
        results: {
          ...resultsComplete,
          data: {
            ...resultsComplete.data,
            results: [
              {
                ...result,
                file: hostile,
                summary: hostile,
                result: {
                  ...result.result,
                  verdict: hostile,
                  explanation: [hostile],
                  probes: [{ ...result.result.probes[0], name: hostile, verdict: hostile }],
                },
              },
            ],
          },
        },
      }),
    );
    await render();

    const { title } = markup.data.proposals[0];
    expect(title).toContain('<img src=x onerror=alert(1)>');
    expect(within(await proposal()).getByText(title)).toBeInTheDocument();
    const shown = await within(await openPackage()).findByLabelText('README.md, as text');
    expect(shown.textContent).toContain(title);
    expect(shown.textContent).toContain(link);
    await userEvent.click(
      screen.getByRole('button', { name: `Show the YAML of ${COMPLETE}` }),
    );
    expect(
      (await screen.findByLabelText(`The stored proposal ${COMPLETE} as YAML`)).textContent,
    ).toBe(markupYaml);
    expect((await results())[0].textContent?.split(hostile).length).toBeGreaterThan(5);

    expect(section().querySelector('img, script, b, [onerror], [onclick]')).toBeNull();
    for (const anchor of section().querySelectorAll('a')) {
      expect(anchor.getAttribute('href')).toMatch(/\/how-to\/complete-a-draft-and-store-it\/$/);
    }
  });

  describe('when an answer does not come', () => {
    it('says a service without the routes lists no stored proposal, and keeps the draft', async () => {
      server.use(replay('/proposals', () => problem(routeNotFound)));

      await render();

      expect(
        await screen.findByText(/^This TARGET service lists no stored proposal/),
      ).toBeInTheDocument();
      expect(await screen.findByTestId('target-experiments-draft')).toBeInTheDocument();
      expect(screen.queryByRole('alert')).toBeNull();
    });

    it('says a service without the package and result routes gives neither', async () => {
      server.use(
        ...storedService({
          package: () => problem(routeNotFound),
          results: () => problem(routeNotFound),
        }),
      );

      await render();
      const block = await openPackage();

      expect(
        await within(block).findByText(/^This TARGET service gives no package/),
      ).toBeInTheDocument();
      expect(
        await screen.findByText(/^This TARGET service gives no result/),
      ).toBeInTheDocument();
      expect(await proposal()).toBeInTheDocument();
      expect(screen.queryByRole('alert')).toBeNull();
    });

    it('keeps any other failure where it is, with its retry', async () => {
      let allowed = false;
      server.use(
        ...storedService({
          proposals: () => (allowed ? storedHub : problem(unauthorized)),
        }),
      );
      await render();

      const alert = await screen.findByRole('alert');
      expect(alert).toHaveTextContent('Access was refused');
      expect(await screen.findByTestId('target-experiments-draft')).toBeInTheDocument();
      allowed = true;
      await userEvent.click(within(alert).getByRole('button', { name: 'Retry' }));

      expect(await proposal()).toBeInTheDocument();
      expect(screen.queryByRole('alert')).toBeNull();
    });

    it('says a proposal is no longer stored when its package is asked for', async () => {
      server.use(...storedService({ package: () => problem(notStored) }));
      await render();

      const block = await openPackage();

      expect(await within(block).findByRole('alert')).toHaveTextContent(notStored.title);
      expect(await proposal()).toBeInTheDocument();
    });

    it('starts the view again when the snapshot is no longer held', async () => {
      const onStale = jest.fn();
      server.use(...storedService({ proposals: () => problem(snapshotNotHeld) }));
      await render(onStale);

      await userEvent.click(
        await screen.findByRole('button', { name: 'Reload on the current snapshot' }),
      );

      await waitFor(() => expect(onStale).toHaveBeenCalledTimes(1));
    });
  });
});
