/**
 * The plugin in a browser, through the proxy of the Backstage test application, against a
 * real `target serve` (task 4.5). The tests are named after the scenarios of spec
 * `topology-visualization` they show; what they compare the page with is read from the
 * service directly, by this process and never by the browser.
 *
 * Every test ends with the checks of `Seen.check` (support/app.ts): the TARGET token reached
 * the browser nowhere, the browser called the application's address only, and every TARGET
 * API request was a GET with the user's Backstage credential to the proxy endpoint.
 */
import crypto from 'node:crypto';
import type { Page } from '@playwright/test';
import { enter, expect, tableNames, test, type Seen } from './support/app';
import {
  ensureService,
  fromService,
  startService,
  stopService,
} from './support/service';
import { PROXY_PATH, settings } from './support/settings';

const DB = 'resource:default/db';
const SNAPSHOT_ID = /^[0-9a-f]{64}$/;

type Envelope = {
  snapshot: { id: string };
  analysis: { excludedTypes: string[]; excludedCounts: Record<string, number> };
};
type Targets = Envelope & {
  data: {
    matched: number;
    total: number;
    targets: {
      ref: string;
      name: string;
      kind: string;
      owner: string | null;
      blastRadius: { count: number };
      fanIn: { direct: number };
      labels: { displayText: string }[];
    }[];
  };
};
type Neighborhood = Envelope & {
  data: { nodes: { ref: string; name: string }[]; edges: unknown[] };
};

const grid = (page: Page) => page.getByRole('grid', { name: 'Data table' });
const snapshotShown = (page: Page) => page.getByTestId('target-snapshot-id');
const problem = (page: Page) => page.getByTestId('target-problem');

/** One answer of the TARGET API through the proxy, as the page received it. */
function proxied(page: Page, route: string, query: Record<string, string> = {}) {
  return page.waitForResponse(response => {
    const url = new URL(response.url());
    return (
      url.pathname === `${PROXY_PATH}api/v1/${route}` &&
      Object.entries(query).every(
        ([name, value]) => url.searchParams.getAll(name).join(',') === value,
      )
    );
  });
}

/** The entity names of the text form of the explorer's canvas, in the order shown. */
function drawnEntities(page: Page): Promise<string[]> {
  return page
    .getByRole('table', { name: 'Entities drawn' })
    .getByRole('rowheader')
    .getByRole('button')
    .allInnerTexts();
}

/** The queries of the TARGET API requests of a test, by route: what the page asked. */
async function asked(seen: Seen, route: string): Promise<URLSearchParams[]> {
  await seen.settled();
  return seen
    .targetRequests()
    .map(request => new URL(request.url))
    .filter(url => url.pathname === `${PROXY_PATH}api/v1/${route}`)
    .map(url => url.searchParams);
}

test.afterAll(async () => {
  await stopService();
});

test.describe('on a snapshot of shared-database', () => {
  test.beforeEach(async () => {
    await ensureService({ catalog: 'shared-database' });
  });

  test('Entry opens the Targets view; Exclusions stated; Table on the shared database fixture', async ({
    page,
  }) => {
    const served = await fromService<Targets>('/api/v1/targets?limit=50');
    const db = served.data.targets.find(target => target.ref === DB)!;

    await enter(page, '/');
    await page.getByRole('link', { name: 'TARGET' }).click();
    await expect(page).toHaveURL(/\/target\/targets$/);
    await expect(page.getByRole('tab', { name: 'Targets' })).toHaveAttribute(
      'aria-selected',
      'true',
    );

    // The snapshot the service serves, its ingestion time, and what was excluded.
    const banner = page.getByRole('region', { name: 'Snapshot' });
    await expect(snapshotShown(page)).toHaveText(served.snapshot.id);
    await expect(banner).toContainText('ingested');
    await expect(banner.locator('time')).toHaveAttribute('datetime', /^\d{4}-\d\d-\d\dT/);
    expect(served.analysis.excludedCounts.library).toBeGreaterThan(0);
    await expect(banner).toContainText(
      `Excluded from the dependency projection: library components (${served.analysis.excludedCounts.library}).`,
    );

    // The rows the service ranks, in its order, and the shared database among them.
    await expect(page.getByTestId('target-targets-count')).toContainText(
      `${served.data.targets.length} of ${served.data.matched} matching targets shown`,
    );
    expect(await tableNames(page)).toEqual(
      served.data.targets.map(target => target.name),
    );
    const row = grid(page).getByRole('row').filter({ hasText: DB });
    await expect(row).toContainText('resource');
    await expect(row).toContainText('team-data');
    await expect(row).toContainText('Potential SPOF');
    await expect(row.getByRole('gridcell').nth(4)).toHaveText(
      String(db.blastRadius.count),
    );
    await expect(
      grid(page).getByRole('columnheader', { name: /Blast radius/ }),
    ).toContainText('upper bound over declared dependencies');
    // No column combines the dimensions.
    const headers = await grid(page).getByRole('columnheader').allInnerTexts();
    expect(headers.filter(header => /score|rank|composite/i.test(header))).toEqual([]);
  });

  test('Sorting is delegated to the API', async ({ page, seen }) => {
    await enter(page, '/target/targets');
    await expect(grid(page)).toBeVisible();
    const pinned = await snapshotShown(page).innerText();

    for (const sort of ['-fan-in', 'fan-in']) {
      const answer = proxied(page, 'targets', { sort });
      await grid(page).getByRole('columnheader', { name: 'Fan-in' }).click();
      const body = (await (await answer).json()) as Targets;
      // The order is the one the API returned for that request, nothing re-ranked here.
      await expect
        .poll(() => tableNames(page))
        .toEqual(body.data.targets.map(target => target.name));
      const fanIn = body.data.targets.map(target => target.fanIn.direct);
      expect(fanIn).toEqual(
        [...fanIn].sort((a, b) => (sort.startsWith('-') ? b - a : a - b)),
      );
    }
    // Both orders were asked of the snapshot the view is pinned to.
    const sorts = (await asked(seen, 'targets')).filter(query =>
      query.get('sort')?.endsWith('fan-in'),
    );
    expect(sorts.map(query => query.get('sort'))).toEqual(['-fan-in', 'fan-in']);
    expect(sorts.map(query => query.get('snapshot'))).toEqual([pinned, pinned]);
  });

  test('Facet by kind', async ({ page, seen }) => {
    const served = await fromService<Targets>('/api/v1/targets?limit=50');
    const resources = served.data.targets.filter(target => target.kind === 'resource');
    expect(resources.length).toBeGreaterThan(0);
    expect(resources.length).toBeLessThan(served.data.targets.length);

    await enter(page, '/target/targets');
    const row = grid(page).getByRole('row').filter({ hasText: DB });
    const before = await row.innerText();

    const filtered = proxied(page, 'targets', { kind: 'resource' });
    await page.getByRole('button', { name: /Kind/ }).click();
    await page.getByRole('option', { name: `Resource (${resources.length})` }).click();
    expect((await filtered).status()).toBe(200);
    await page.keyboard.press('Escape');

    await expect
      .poll(() => tableNames(page))
      .toEqual(resources.map(target => target.name));
    const active = page.getByRole('grid', { name: 'Active facets' });
    await expect(active).toContainText('Kind: Resource');
    // A facet changes which rows are listed, never a value of a row.
    expect(await row.innerText()).toBe(before);

    const cleared = proxied(page, 'targets');
    await page.getByRole('button', { name: 'Clear facets' }).click();
    await cleared;
    await expect
      .poll(() => tableNames(page))
      .toEqual(served.data.targets.map(target => target.name));
    await expect(active).toHaveCount(0);

    const kinds = (await asked(seen, 'targets')).map(query => query.getAll('kind'));
    expect(kinds).toEqual([[], ['resource'], []]);
  });

  test('Blast radius label: the dossier of the selected target', async ({ page, seen }) => {
    await enter(page, '/target/targets');
    const pinned = await snapshotShown(page).innerText();

    await grid(page).getByRole('link', { name: 'db', exact: true }).click();
    await expect(page).toHaveURL(/\/target\/targets\?ref=resource%3Adefault%2Fdb$/);
    const panel = page.getByTestId('target-dossier-panel');
    await expect(panel.getByRole('heading', { name: 'Dossier of db' })).toBeVisible();
    await expect(panel).toContainText('Potential SPOF');
    await expect(panel).toContainText('upper bound over declared dependencies');
    // One snapshot per view: the dossier is asked of the table's snapshot and says so.
    await expect(page.getByTestId('target-dossier-snapshot')).toHaveText(pinned);
    const dossiers = await asked(seen, 'dossier');
    expect(dossiers.map(query => [query.get('ref'), query.get('snapshot')])).toEqual([
      [DB, pinned],
    ]);
    // The wording rules hold on the whole page.
    const text = await page.locator('body').innerText();
    expect(text).not.toMatch(/redundant|alternative path|fallback/i);
    expect(text.match(/SPOF/g)?.length).toBe(text.match(/Potential SPOF/g)?.length);
  });

  test('What-if from the selected target: it runs and nothing is modified', async ({
    page,
    seen,
  }) => {
    await enter(page, `/target/targets?ref=${encodeURIComponent(DB)}`);
    const pinned = await snapshotShown(page).innerText();
    const rows = await tableNames(page);

    await page.getByRole('button', { name: 'Run the what-if' }).click();
    const result = page.getByTestId('target-whatif-result');
    await expect(result).toBeVisible();
    await expect(page.getByTestId('target-whatif-unchanged')).toContainText(
      'Nothing was modified',
    );
    await expect(page.getByTestId('target-whatif-unchanged')).toContainText(pinned);
    await expect(result).toContainText('Entities that lose a required dependency');

    const whatIfs = await asked(seen, 'whatif');
    expect(
      whatIfs.map(query => [query.getAll('remove'), query.get('snapshot')]),
    ).toEqual([[[DB], pinned]]);
    // The table and the snapshot shown are what they were.
    expect(await tableNames(page)).toEqual(rows);
    await expect(snapshotShown(page).first()).toHaveText(pinned);
  });

  test('From dossier to explorer; Expanding a node; Node details', async ({ page, seen }) => {
    const around = await fromService<Neighborhood>(
      `/api/v1/graph/neighborhood?ref=${DB}&depth=1&direction=both`,
    );

    await enter(page, `/target/targets?ref=${encodeURIComponent(DB)}`);
    const pinned = await snapshotShown(page).innerText();
    await page.getByRole('link', { name: 'Open in the Topology Explorer' }).click();

    // The explorer, centred on the same target and on the same snapshot.
    await expect(page).toHaveURL(url => url.pathname === '/target/explorer');
    const address = new URL(page.url()).searchParams;
    expect([address.get('ref'), address.get('snapshot')]).toEqual([DB, pinned]);
    await expect(page.getByTestId('target-explorer-centre')).toHaveText('Centred on db');
    await expect(snapshotShown(page)).toHaveText(pinned);
    await expect(page.getByRole('region', { name: 'Snapshot' })).toContainText(
      'library components (1)',
    );

    // The neighbourhood the API returns, drawn and said as text.
    const canvas = page.getByTestId('target-graph-canvas');
    await expect(canvas).toBeVisible();
    await expect(canvas).toHaveAttribute(
      'aria-label',
      new RegExp(
        `^Declared dependency neighborhood of db: ${around.data.nodes.length} entities and ${around.data.edges.length} declared dependency edges`,
      ),
    );
    await expect(canvas.locator('canvas').first()).toBeVisible();
    const drawn = await drawnEntities(page);
    expect([...drawn].sort()).toEqual(around.data.nodes.map(node => node.name).sort());
    await expect(
      page
        .getByRole('table', { name: 'Declared dependencies drawn' })
        .locator('tbody tr'),
    ).toHaveCount(around.data.edges.length);
    await expect(page.getByTestId('target-explorer-legend')).toContainText(
      'an arrow goes from the entity that requires to the entity that is required',
    );

    // Selecting a drawn entity shows what the catalog declares about it.
    await page
      .getByRole('table', { name: 'Entities drawn' })
      .getByRole('button', { name: 'o1', exact: true })
      .click();
    const details = page.getByTestId('target-explorer-details');
    await expect(details.getByRole('heading')).toHaveText('Selected: o1');
    await expect(details).toContainText('component:default/o1');
    await expect(details).toContainText('team-orders');
    await expect(details).toContainText('orders');
    await expect(details.getByRole('link', { name: 'Dossier of this entity' })).toHaveAttribute(
      'href',
      '/target/targets?ref=component%3Adefault%2Fo1',
    );

    // Expanding it adds what the API returns for it and removes nothing.
    const expansion = proxied(page, 'graph/neighborhood', { ref: 'component:default/o1' });
    await details.getByRole('button', { name: 'Expand its neighbors' }).click();
    const more = (await (await expansion).json()) as Neighborhood;
    const added = more.data.nodes
      .map(node => node.name)
      .filter(name => !drawn.includes(name));
    expect(added.length).toBeGreaterThan(0);
    await expect
      .poll(async () => [...(await drawnEntities(page))].sort())
      .toEqual([...drawn, ...added].sort());

    // Every neighbourhood was asked of the pinned snapshot.
    const neighborhoods = await asked(seen, 'graph/neighborhood');
    expect(neighborhoods.map(query => [query.get('ref'), query.get('snapshot')])).toEqual([
      [DB, pinned],
      ['component:default/o1', pinned],
    ]);
  });

  test('Explorer has its own address; No entity chosen; Start from search', async ({
    page,
    seen,
  }) => {
    await enter(page, '/target/explorer');
    await expect(page.getByTestId('target-explorer-empty')).toContainText(
      'No entity is chosen',
    );
    await expect(page.getByTestId('target-explorer-overview')).toBeVisible();
    await expect(snapshotShown(page)).toHaveText(SNAPSHOT_ID);
    // No individual entity is drawn, and no neighbourhood was asked for.
    await expect(page.getByTestId('target-graph-canvas')).toHaveCount(0);
    expect(await asked(seen, 'graph/neighborhood')).toEqual([]);
    const pinned = await snapshotShown(page).innerText();

    const found = proxied(page, 'targets', { q: 'db' });
    const search = page.getByRole('searchbox', { name: 'Find an entity by name' });
    await search.fill('db');
    await search.press('Enter');
    expect((await found).status()).toBe(200);
    await page.getByRole('button', { name: 'Centre the explorer on db' }).click();

    await expect(page.getByTestId('target-explorer-centre')).toHaveText('Centred on db');
    const address = new URL(page.url()).searchParams;
    expect([address.get('ref'), address.get('snapshot')]).toEqual([DB, pinned]);
    await expect(page.getByTestId('target-graph-canvas')).toBeVisible();

    // The address alone opens the explorer centred on that target.
    await enter(page, `/target/explorer?ref=${encodeURIComponent('component:default/o1')}`);
    await expect(page.getByTestId('target-explorer-centre')).toHaveText('Centred on o1');
  });

  test('Requests go through the proxy', async ({ page, seen }) => {
    await enter(page, '/target/targets');
    await expect(grid(page)).toBeVisible();
    await page.getByRole('tab', { name: 'Topology Explorer' }).click();
    await expect(page.getByTestId('target-explorer-overview')).toBeVisible();
    await enter(page, `/target/explorer?ref=${encodeURIComponent(DB)}`);
    await expect(page.getByTestId('target-graph-canvas')).toBeVisible();

    await seen.settled();
    const requests = seen.targetRequests();
    // Both views asked the API, and `Seen.check` holds each request to the proxy endpoint.
    expect(
      [...new Set(requests.map(request => new URL(request.url).pathname))].sort(),
    ).toEqual(
      ['graph/neighborhood', 'graph/overview', 'targets'].map(
        route => `${PROXY_PATH}api/v1/${route}`,
      ),
    );
    expect(requests.map(request => request.method)).toEqual(requests.map(() => 'GET'));
    // Every one succeeded.
    const answers = seen.responses.filter(response =>
      new URL(response.url).pathname.startsWith(PROXY_PATH),
    );
    expect(answers.length).toBe(requests.length);
    expect(answers.map(answer => answer.status)).toEqual(answers.map(() => 200));
    // None went to the service's own address, whatever its path.
    expect(
      seen.requests.filter(request => new URL(request.url).port === String(settings.port)),
    ).toEqual([]);
    // The credential each carries is the user's Backstage one: the proxy asks for it.
    expect(
      requests.filter(request => !request.headers.authorization?.startsWith('Bearer ')),
    ).toEqual([]);
    // The recorder these checks rest on does see bodies and pages: the snapshot id, which
    // is no secret, is found in both.
    const snapshot = await snapshotShown(page).innerText();
    await seen.look();
    const places = seen.whereIs(snapshot);
    expect(places).toContain(`the body of the response of ${PROXY_PATH}api/v1/targets`);
    expect(places.some(place => place.startsWith('the HTML of the page'))).toBe(true);
  });
});

test.describe('on a snapshot of the catalog of the application', () => {
  test.beforeEach(async () => {
    await ensureService({ catalog: 'backstage-catalog' });
  });

  test('Link from the dossier panel: Catalog Graph rooted at the entity', async ({ page }) => {
    const ref = 'resource:default/orders-db';
    await enter(page, `/target/targets?ref=${encodeURIComponent(ref)}`);
    const links = page.getByTestId('target-dossier-links');
    await expect(links.getByRole('link', { name: 'Catalog entity page' })).toHaveAttribute(
      'href',
      '/catalog/default/resource/orders-db',
    );

    await links.getByRole('link', { name: 'Catalog Graph rooted at this entity' }).click();
    await expect(page).toHaveURL(url => url.pathname === '/catalog-graph');
    expect(new URL(page.url()).searchParams.getAll('rootEntityRefs[]')).toEqual([ref]);
    // The page of the Catalog Graph plugin, with the entity as the root of its graph.
    await expect(page.getByRole('heading', { name: 'Catalog Graph' })).toBeVisible();
    await expect(page.locator('svg').getByText('orders-db').first()).toBeVisible();
  });
});

test.describe('when the API is unavailable or unauthorized', () => {
  test('Service down; Retry succeeds', async ({ page }) => {
    await stopService();
    await enter(page, '/target/targets');

    // The frame of the page stays, with a text error state in place of the table.
    await expect(page.getByRole('tab', { name: 'Targets' })).toBeVisible();
    await expect(problem(page)).toContainText('TARGET is unavailable');
    await expect(problem(page).getByRole('button', { name: 'Retry' })).toBeVisible();
    await expect(grid(page)).toHaveCount(0);
    await expect(page.getByTestId('target-targets-count')).toHaveCount(0);
    expect(await page.locator('body').innerText()).not.toMatch(/\n\s+at \S+ \(/);

    // Still down: the retry is answered the same way.
    await problem(page).getByRole('button', { name: 'Retry' }).click();
    await expect(problem(page)).toContainText('TARGET is unavailable');

    await startService({ catalog: 'shared-database' });
    await problem(page).getByRole('button', { name: 'Retry' }).click();
    await expect(grid(page)).toBeVisible();
    await expect(problem(page)).toHaveCount(0);
    await expect(snapshotShown(page)).toHaveText(SNAPSHOT_ID);
    expect((await tableNames(page)).length).toBeGreaterThan(0);
  });

  test('Unauthorized', async ({ page, seen }) => {
    // The service asks for a token the proxy does not send.
    const other = `e2e-other-${crypto.randomBytes(16).toString('hex')}`;
    await startService({ catalog: 'shared-database', token: other });

    const views: [path: string, route: string][] = [
      ['/target/explorer', 'graph/overview'],
      [`/target/explorer?ref=${encodeURIComponent(DB)}`, 'graph/neighborhood'],
      ['/target/targets', 'targets'],
    ];
    for (const [path, route] of views) {
      const refused = proxied(page, route);
      await enter(page, path);
      expect((await refused).status()).toBe(401);
      await expect(problem(page)).toContainText('Access was refused');
      await expect(problem(page)).toContainText('Sign in to Backstage');
      await expect(problem(page)).toContainText('contact the operator');
      // Nothing is shown as a result, and nothing of the answer but the state above.
      await expect(snapshotShown(page)).toHaveCount(0);
      await expect(grid(page)).toHaveCount(0);
      await expect(page.getByTestId('target-graph-canvas')).toHaveCount(0);
      expect(await page.locator('body').innerText()).not.toMatch(/\n\s+at \S+ \(/);
      await seen.look();
    }
    // Neither token is anywhere in what the browser saw.
    await seen.settled();
    expect(seen.whereIs(other)).toEqual([]);
  });
});

test.describe('Snapshot no longer held', () => {
  test('more rows: the cursor of a snapshot the service lost is answered 410', async ({
    page,
  }) => {
    await startService({ catalog: 'generated' });
    await enter(page, '/target/targets');
    await expect(page.getByTestId('target-targets-count')).toContainText(
      /^50 of \d+ matching targets shown/,
    );
    const first = await snapshotShown(page).innerText();

    // Loading further rows: the next page, asked with the cursor of the previous one.
    const next = proxied(page, 'targets');
    await page.getByRole('button', { name: 'Load more rows' }).click();
    const second = await next;
    expect(second.status()).toBe(200);
    expect(new URL(second.url()).searchParams.get('cursor')).toBeTruthy();
    await expect(page.getByTestId('target-targets-count')).toContainText(
      /^100 of \d+ matching targets shown/,
    );
    const stale = await tableNames(page);
    expect(new Set(stale).size).toBe(100);

    // The service now serves another snapshot and holds the first no longer.
    await startService({ catalog: 'shared-database' });
    const current = await fromService<Targets>('/api/v1/targets?limit=50');
    expect(current.snapshot.id).not.toBe(first);

    const gone = proxied(page, 'targets');
    await page.getByRole('button', { name: 'Load more rows' }).click();
    expect((await gone).status()).toBe(410);
    await expect(problem(page)).toContainText('The data was refreshed');
    // The stale rows are not shown beside the notice, and none is combined with new ones.
    await expect(grid(page)).toHaveCount(0);

    await problem(page).getByRole('button', { name: 'Reload on the current snapshot' }).click();
    await expect(snapshotShown(page)).toHaveText(current.snapshot.id);
    expect(await tableNames(page)).toEqual(
      current.data.targets.map(target => target.name),
    );
  });

  test('expanding a node: a snapshot the service lost is answered 404', async ({ page }) => {
    await startService({ catalog: 'shared-database' });
    await enter(page, `/target/explorer?ref=${encodeURIComponent(DB)}`);
    await expect(page.getByTestId('target-explorer-centre')).toHaveText('Centred on db');
    const first = await snapshotShown(page).innerText();
    const drawn = await drawnEntities(page);

    // The same catalog one entity later, as a refresh would have found it.
    await startService({ catalog: 'shared-database-next' });
    const current = await fromService<Neighborhood>(
      `/api/v1/graph/neighborhood?ref=${DB}&depth=1&direction=both`,
    );
    expect(current.snapshot.id).not.toBe(first);

    await page
      .getByRole('table', { name: 'Entities drawn' })
      .getByRole('button', { name: 'o1', exact: true })
      .click();
    const gone = proxied(page, 'graph/neighborhood', { ref: 'component:default/o1' });
    await page.getByRole('button', { name: 'Expand its neighbors' }).click();
    const answer = await gone;
    expect(answer.status()).toBe(404);
    expect(new URL(answer.url()).searchParams.get('snapshot')).toBe(first);
    await expect(problem(page)).toContainText('The data was refreshed');
    // A snapshot that is gone takes the canvas with it: the notice stands alone, and no
    // entity of the first snapshot is shown beside anything of the current one.
    await expect(page.getByTestId('target-graph-canvas')).toHaveCount(0);
    await expect(page.getByRole('table', { name: 'Entities drawn' })).toHaveCount(0);

    await problem(page).getByRole('button', { name: 'Reload on the current snapshot' }).click();
    await expect(snapshotShown(page)).toHaveText(current.snapshot.id);
    await expect(page.getByTestId('target-explorer-centre')).toHaveText('Centred on db');
    expect(new URL(page.url()).searchParams.get('snapshot')).toBeNull();
    expect([...(await drawnEntities(page))].sort()).toEqual(
      current.data.nodes.map(node => node.name).sort(),
    );
  });
});
