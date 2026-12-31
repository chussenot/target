/**
 * The Experiments section of the dossier panel in a browser, through the proxy of the
 * Backstage test application, against a real `target serve` that reads a proposals directory:
 * the snapshot of `workload-hints`, a copy of `fixtures/directories/stored`, and `kind-test`
 * allowed. The tests are named after the scenarios of spec `topology-visualization` of the
 * change `experiment-proposals` they show.
 *
 * Every test ends with the checks of `Seen.check` (support/app.ts). After the whole run
 * `scripts/e2e.sh` reads the log of every service, which must hold GET requests and nothing
 * else, and compares the proposals directory with what it was before the first test.
 */
import fs from 'node:fs';
import path from 'node:path';
import type { Download, Locator, Page } from '@playwright/test';
import { enter, expect, test } from './support/app';
import {
  ensureService,
  fromService,
  requestsLogged,
  startService,
  stopService,
  textFromService,
} from './support/service';
import { APP_URL, PROXY_PATH, settings, type Catalog } from './support/settings';

const HUB = 'component:default/hub-selector';
const COMPLETE = 'tgt-hub-selector-97126965a5';
const GOLDEN = path.join(__dirname, '..', 'fixtures', 'proposals', 'complete', 'golden');
const PACKAGED = [
  'README.md',
  'manifests/chaosengine.yaml',
  'manifests/chaosexperiment-pod-delete.yaml',
  'package.json',
];
const HOW_TO = 'https://chussenot.github.io/target/how-to/complete-a-draft-and-store-it/';
const HOW_TO_LINK = 'How to complete a draft, outside this page';

const SERVING = {
  catalog: 'workload-hints' as Catalog,
  proposals: { directory: settings.proposalsDir, allowedEnvironment: 'kind-test' },
};

type Draft = {
  snapshot: { id: string; firstIngestedAt: string };
  data: {
    proposal: { title: string; resolution: { field: string; source: string }[] };
  };
};
/** The dossier has no envelope: it is the document the command writes. */
type Dossier = { impact: { transitive: { count: number } } };

const section = (page: Page) => page.getByRole('region', { name: 'Experiments' });
const draft = (page: Page) => page.getByTestId('target-experiments-draft');
const row = (page: Page, name: string) =>
  page
    .getByRole('grid', { name: 'Data table' })
    .getByRole('row')
    .filter({ has: page.getByRole('link', { name, exact: true }) });

/** Selects a target as a user does, by its name in the table, and waits for its section. */
async function select(page: Page, name: string): Promise<void> {
  await enter(page, '/target/targets');
  await row(page, name).getByRole('link', { name, exact: true }).click();
  await expect(
    page
      .getByTestId('target-dossier-panel')
      .getByRole('heading', { name: `Dossier of ${name}` }),
  ).toBeVisible();
  await expect(section(page)).toBeVisible();
  await quiet(page);
}

/** Waits until nothing of the section is still being read. */
async function quiet(page: Page): Promise<void> {
  await expect(section(page).getByText(/^Loading/)).toHaveCount(0);
}

/** The bytes of a file the browser saved. */
async function saved(download: Download): Promise<Buffer> {
  expect(await download.failure()).toBeNull();
  return fs.readFileSync(await download.path());
}

async function downloaded(page: Page, control: Locator): Promise<Download> {
  const download = page.waitForEvent('download');
  await control.click();
  return download;
}

/** Everything in the section a user can press or follow, by the name it is shown under. */
const controls = (page: Page): Promise<string[]> =>
  section(page)
    .locator(
      'a, button, input, select, textarea, summary, [contenteditable], [tabindex]:not([tabindex="-1"]), ' +
        '[role="button"], [role="link"], [role="menuitem"], [role="tab"], [role="switch"], [role="checkbox"]',
    )
    .evaluateAll(found =>
      found.map(control => control.getAttribute('aria-label') ?? control.textContent ?? ''),
    );

test.describe('Experiments, on workload-hints and a proposals directory', () => {
  test.beforeEach(async () => {
    await ensureService(SERVING);
  });
  test.afterAll(async () => {
    await stopService();
  });

  test('Section for a labelled hub; Complete proposal with results; Supporting result', async ({
    page,
    seen,
  }) => {
    const ref = encodeURIComponent(HUB);
    const served = await fromService<Draft>(`/api/v1/proposal?ref=${ref}`);
    const dossier = await fromService<Dossier>(`/api/v1/dossier?ref=${ref}`);
    const radius = String(dossier.impact.transitive.count);

    await select(page, 'hub-selector');

    // The draft, each fact with its source, and what is left for a person.
    await expect(
      draft(page).getByRole('heading', {
        name: 'Draft proposal for the label Potential SPOF',
      }),
    ).toBeVisible();
    await expect(draft(page)).toContainText(served.data.proposal.title);
    const facts = draft(page).getByRole('table', { name: 'Facts and their sources' });
    await expect(facts.locator('tbody tr')).toHaveCount(
      served.data.proposal.resolution.length,
    );
    await expect(
      facts.getByRole('row').filter({ hasText: 'app=hub-selector' }),
    ).toContainText('declared');
    const missing = served.data.proposal.resolution.filter(
      ({ source }) => source === 'missing',
    );
    expect(missing.length).toBeGreaterThan(0);
    await expect(
      draft(page).getByRole('list', { name: 'What blocks an export' }).getByRole('listitem'),
    ).toHaveCount(missing.length);
    await expect(page.getByTestId('target-experiments-hints-age')).toContainText(
      served.snapshot.firstIngestedAt,
    );

    // The stored proposal, its three facts each under a heading of its own.
    const stored = section(page).getByRole('group', {
      name: `Stored proposal ${COMPLETE}`,
      exact: true,
    });
    for (const [heading, says] of [
      ['Completeness', 'completeness: complete'],
      ['Origin', 'origin: current'],
      ['Results', 'results: 2'],
    ]) {
      await expect(stored.getByRole('heading', { name: heading, exact: true })).toBeVisible();
      await expect(stored.getByText(says, { exact: true })).toBeVisible();
    }
    await expect(stored).toContainText('Workload hints are not compared');
    await expect(
      section(page).getByRole('list', { name: 'Files not read' }),
    ).toContainText('broken.yaml');

    // A result that supports, in a block of its own, and one made for another version.
    const results = section(page).getByRole('group', { name: /^Result of one run/ });
    await expect(results).toHaveCount(2);
    const supporting = results.filter({ hasText: 'The result supports the hypothesis' });
    await expect(supporting).toHaveCount(1);
    await expect(supporting).toHaveAccessibleName(/made for this version of the proposal$/);
    await expect(supporting).not.toContainText('SPOF');
    await expect(
      results.filter({ hasText: 'The result contradicts the hypothesis' }),
    ).toHaveAccessibleName(/made for another version of the proposal$/);

    // Beside it the label is what it was, with its evidence, in the panel and in the table.
    const label = page.getByTestId('target-dossier-label-potential-spof');
    await expect(label.getByText('Potential SPOF', { exact: true })).toBeVisible();
    await expect(label.getByText(radius, { exact: true }).first()).toBeVisible();
    await expect(label).not.toContainText(/supports|contradicts/);
    await expect(row(page, 'hub-selector')).toContainText('Potential SPOF');
    await expect(row(page, 'hub-selector').getByRole('gridcell').nth(4)).toHaveText(radius);

    // The wording rules hold on the whole page, and the section says what TARGET does not do.
    await expect(section(page)).toContainText(
      'TARGET executes nothing and records no approval',
    );
    const text = await page.locator('body').innerText();
    expect(text).not.toMatch(
      /\b(redundant|alternative path|fallback|proves|proof|confirms|disproves|approved)\b/i,
    );
    expect(text).not.toMatch(/(?<!Potential )SPOF/);

    // The draft and the list were asked of the snapshot of the view.
    await seen.settled();
    const asked = seen
      .targetRequests()
      .map(request => new URL(request.url))
      .filter(url => /\/proposals?$/.test(url.pathname));
    expect(asked.map(url => url.pathname).sort()).toEqual([
      `${PROXY_PATH}api/v1/proposal`,
      `${PROXY_PATH}api/v1/proposals`,
    ]);
    expect(asked.map(url => url.searchParams.get('snapshot'))).toEqual(
      asked.map(() => served.snapshot.id),
    );
  });

  test('Preview of the complete proposal; Download of a file', async ({ page, seen }) => {
    await select(page, 'hub-selector');
    await page.getByRole('button', { name: `Show the package of ${COMPLETE}` }).click();
    const block = section(page).getByRole('group', { name: `Litmus package of ${COMPLETE}` });
    await expect(block.locator('pre')).toHaveCount(PACKAGED.length);
    await expect(block).toContainText('Litmus 3.33.0 has no opt-in of the workload');
    await expect(block.getByLabel('manifests/chaosengine.yaml, as text')).toContainText(
      'engineState: stop',
    );

    // The list of the test is the golden package, whole.
    const golden = fs
      .readdirSync(GOLDEN, { recursive: true, withFileTypes: true })
      .filter(entry => entry.isFile())
      .map(entry => path.relative(GOLDEN, path.join(entry.parentPath, entry.name)));
    expect(golden.sort()).toEqual(PACKAGED);

    const asked = seen.targetRequests().length;
    for (const file of PACKAGED) {
      const expected = fs.readFileSync(path.join(GOLDEN, file));
      expect(await block.getByLabel(`${file}, as text`).textContent()).toBe(
        expected.toString('utf8'),
      );
      const download = await downloaded(
        page,
        block.getByRole('button', { name: `Download ${file}`, exact: true }),
      );
      expect(download.suggestedFilename()).toBe(path.basename(file));
      // Saved from the text already read: the address is one of the page, not of an API.
      expect(download.url()).toMatch(new RegExp(`^blob:${APP_URL}/`));
      expect((await saved(download)).equals(expected), `the bytes of ${file}`).toBe(true);
    }
    // A download asks nothing more, and no link leads to the service or to the proxy.
    expect(seen.targetRequests().length).toBe(asked);
    const links = await page
      .locator('a[href]')
      .evaluateAll(found => found.map(link => (link as HTMLAnchorElement).href));
    expect(links.length).toBeGreaterThan(0);
    expect(
      links.filter(href => href.includes('/api/') || href.startsWith(settings.serviceUrl)),
    ).toEqual([]);
  });

  test('Refusal shown with its reason', async ({ page }) => {
    // It carries a label, and one that gives no draft.
    await select(page, 'u1');

    const refusal = page.getByTestId('target-experiments-refusal');
    await expect(refusal).toContainText('No experiment is proposed for this target');
    await expect(refusal).toContainText('which gives no draft');
    await expect(refusal).toContainText('Reason: label-not-supported');
    // An expected answer: no error, no draft and nothing to press.
    await expect(page.getByTestId('target-problem')).toHaveCount(0);
    await expect(draft(page)).toHaveCount(0);
    await expect(section(page)).toContainText(
      'No stored proposal names this target as its origin.',
    );
    expect(await controls(page)).toEqual([]);
  });

  test('Controls of the section; The service saw GET only', async ({
    page,
    context,
    seen,
  }) => {
    // A service of its own, so that its log holds this test and nothing else.
    await startService(SERVING);
    await context.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: APP_URL });
    await select(page, 'hub-selector');

    const met = new Set<string>();
    const pressed: string[] = [];
    const meet = async () => {
      await quiet(page);
      for (const name of await controls(page)) met.add(name);
    };
    /** Activates one control by the name it is shown under. */
    const press = async (name: string, activate = (control: Locator) => control.click()) => {
      await meet();
      pressed.push(name);
      await activate(section(page).getByRole('button', { name, exact: true }));
      await meet();
    };
    /** Copies, and holds the clipboard and the text shown to what the service gives. */
    const copy = async (name: string, shown: string, query: string) => {
      await press(name);
      await expect(section(page).getByText('Copied.', { exact: true }).last()).toBeVisible();
      const expected = await textFromService(`/api/v1/proposal?${query}&format=yaml`);
      expect(await section(page).getByLabel(shown).textContent()).toBe(expected);
      expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(expected);
    };

    await press('Show the draft for Fan-in hub');
    await expect(
      draft(page).getByRole('heading', { name: 'Draft proposal for the label Fan-in hub' }),
    ).toBeVisible();
    await press('Show the draft for Potential SPOF');
    await expect(
      draft(page).getByRole('heading', {
        name: 'Draft proposal for the label Potential SPOF',
      }),
    ).toBeVisible();

    await press('Show the YAML');
    await copy(
      'Copy the YAML',
      'The draft as YAML',
      `ref=${encodeURIComponent(HUB)}&label=potential-spof`,
    );
    await press(`Show the YAML of ${COMPLETE}`);
    await copy(
      `Copy the YAML of ${COMPLETE}`,
      `The stored proposal ${COMPLETE} as YAML`,
      `id=${COMPLETE}`,
    );

    // The one link leaves Backstage. It is followed up to the navigation, which is held back:
    // the browser of this test asks no other address, and `Seen.check` fails if it does.
    await meet();
    const link = section(page).getByRole('link', { name: HOW_TO_LINK });
    pressed.push(HOW_TO_LINK);
    await link.evaluate(element => {
      // Before any handler of the page, and for every click it would make in turn.
      window.addEventListener(
        'click',
        event => {
          const anchor = (event.target as Element).closest('a');
          if (anchor === element) {
            event.preventDefault();
            document.body.dataset.e2eFollowed = `${anchor.target} ${anchor.href}`;
          }
        },
        { capture: true },
      );
    });
    await link.click();
    await expect(page.locator('body')).toHaveAttribute(
      'data-e2e-followed',
      `_blank ${HOW_TO}`,
    );
    expect(context.pages()).toHaveLength(1);

    await press(`Show the package of ${COMPLETE}`);
    for (const file of PACKAGED) {
      await press(`Download ${file}`, async control => {
        await saved(await downloaded(page, control));
      });
    }

    await press('Hide the YAML');
    await press(`Hide the YAML of ${COMPLETE}`);
    await press(`Hide the package of ${COMPLETE}`);
    await expect(section(page).locator('pre')).toHaveCount(0);

    // Every control the section showed at any moment was activated, once.
    expect([...met].sort()).toEqual([...pressed].sort());
    expect(context.pages()).toHaveLength(1);

    // What the service logged is what the browser and this process asked, by GET alone. The
    // proof is not empty: every route of the section is in it.
    const routes = ['proposal', 'proposal/package', 'proposals', 'results'].map(
      route => `/api/v1/${route}`,
    );
    await expect
      .poll(() => requestsLogged().map(({ route }) => route))
      .toEqual(expect.arrayContaining(routes));
    expect([...new Set(requestsLogged().map(({ method }) => method))]).toEqual(['GET']);
    await seen.settled();
    const sent = seen
      .targetRequests()
      .map(request => new URL(request.url).pathname.replace(PROXY_PATH, '/'));
    expect([...new Set(sent)].filter(route => routes.includes(route)).sort()).toEqual(routes);
  });
});
