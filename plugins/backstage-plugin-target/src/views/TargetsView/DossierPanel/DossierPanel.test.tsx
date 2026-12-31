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
import bridgeDossier from '../../../__testUtils__/recorded/bridge/dossier-l1.json';
import diamondDossier from '../../../__testUtils__/recorded/diamond/dossier-d.json';
import largeDossier from '../../../__testUtils__/recorded/generated-large/dossier-first.json';
import notFound from '../../../__testUtils__/recorded/problems/not-found.json';
import routeNotFound from '../../../__testUtils__/recorded/problems/route-not-found.json';
import unauthorized from '../../../__testUtils__/recorded/problems/unauthorized.json';
import dbDossier from '../../../__testUtils__/recorded/shared-database/dossier-db.json';
import { problem, replay, testApi, type Seen } from '../../../__testUtils__/api';
import {
  catalogEntityRouteRef,
  catalogGraphRouteRef,
  explorerRouteRef,
} from '../../../routes';
import { DossierPanel } from './DossierPanel';

const dbMarkdown = readFileSync(
  join(__dirname, '../../../__testUtils__/recorded/shared-database/dossier-db.md.txt'),
  'utf8',
);

const noop = () => {};

const render = (
  entityRef: string,
  snapshot: string,
  options: { catalogGraph?: boolean; onStale?: () => void } = {},
) =>
  renderInTestApp(
    <DossierPanel
      entityRef={entityRef}
      snapshot={snapshot}
      onClose={noop}
      onStale={options.onStale ?? noop}
    />,
    {
      apis: [testApi()],
      mountedRoutes: {
        '/target/explorer': explorerRouteRef,
        '/catalog/:namespace/:kind/:name': catalogEntityRouteRef,
        ...(options.catalogGraph === false
          ? {}
          : { '/catalog-graph': catalogGraphRouteRef }),
      },
    },
  );

const markdownAnswer = (text: string) => () =>
  new Response(text, {
    headers: { 'content-type': 'text/markdown; charset=utf-8' },
  });

/** The dossier as JSON, or as Markdown when the request asks for that form. */
const dossierService = (document: unknown, markdown: string, seen: Seen[] = []) =>
  replay(
    '/dossier',
    url =>
      url.searchParams.get('format') === 'md'
        ? markdownAnswer(markdown)()
        : HttpResponse.json(document as Record<string, unknown>),
    seen,
  );

const section = (id: string) => within(screen.getByTestId(`target-dossier-${id}`));
const items = (list: HTMLElement) =>
  within(list)
    .getAllByRole('listitem')
    .map(item => item.textContent);

describe('DossierPanel', () => {
  // These tests are about the rest of the panel. The service they replay is one without the
  // proposal routes, as an older one is: the panel must be whole on it.
  const server = setupServer(
    replay('/proposal', () => problem(routeNotFound)),
    replay('/proposals', () => problem(routeNotFound)),
  );
  registerMswTestHooks(server);

  it('shows the dossier of the shared database as the API returns it', async () => {
    server.use(dossierService(dbDossier, dbMarkdown));

    await render('resource:default/db', dbDossier.snapshot.id);

    expect(
      await screen.findByRole('heading', { name: 'Dossier of db' }),
    ).toBeInTheDocument();
    // Labels with their evidence.
    const spof = within(screen.getByTestId('target-dossier-label-potential-spof'));
    expect(spof.getByText(dbDossier.why[0].label.rule)).toBeInTheDocument();
    expect(spof.getByText('Potential SPOF floor')).toBeInTheDocument();
    expect(
      within(screen.getByTestId('target-dossier-label-shared-resource')).getByText(
        'Shared resource',
      ),
    ).toBeInTheDocument();
    // Blast radius with its breakdowns.
    const impact = section('impact');
    expect(impact.getByText('Blast radius: 5')).toBeInTheDocument();
    expect(items(impact.getByRole('list', { name: 'Direct dependents' }))).toEqual(
      dbDossier.impact.direct.ids,
    );
    expect(
      within(impact.getByRole('table', { name: 'Transitive dependents' }))
        .getAllByRole('rowheader')
        .map(header => header.textContent),
    ).toEqual(dbDossier.impact.transitive.entities.map(entity => entity.ref));
    for (const [table, row] of [
      ['Kind', 'component 5'],
      ['Declared system', 'system:default/orders 2'],
      ['Declared domain', 'domain:default/retail 5'],
      ['Declared owner', 'group:default/team-web 1'],
    ]) {
      expect(
        within(impact.getByRole('table', { name: table })).getByRole('row', {
          name: row,
        }),
      ).toBeInTheDocument();
    }
    // Shared resources and who requires them.
    const surfaces = section('surfaces');
    expect(surfaces.getByTestId('target-dossier-resource')).toHaveTextContent(
      'Resource resource:default/db (the target)',
    );
    expect(surfaces.getByTestId('target-dossier-resource')).toHaveTextContent(
      'shared: its direct dependents span several declared systems or owners.',
    );
    expect(
      within(surfaces.getByRole('table', { name: 'Required by' })).getAllByRole(
        'rowheader',
      ),
    ).toHaveLength(4);
    // An edge says in words which end requires which.
    expect(
      items(
        surfaces.getByRole('list', {
          name: 'Declared dependency edges of the target',
        }),
      )[0],
    ).toMatch(/^component:default\/o1 requires resource:default\/db \(infrastructure;/);
    // Questions, unknowns and confidence.
    expect(items(section('questions').getByRole('list'))).toEqual(
      dbDossier.questions.map(question => question.text),
    );
    expect(items(section('unknowns').getByRole('list'))).toEqual(
      dbDossier.unknowns.map(unknown => unknown.text),
    );
    const confidence = section('confidence');
    expect(confidence.getByText(`Confidence: ${dbDossier.confidence.level}`)).toBeInTheDocument();
    expect(confidence.getByText('Owner declared')).toBeInTheDocument();
    expect(
      confidence.getByText('passed: group:default/team-data'),
    ).toBeInTheDocument();
  });

  it('tells impact from exposure in words, each a region of its own', async () => {
    server.use(dossierService(bridgeDossier, ''));

    await render('component:default/l1', bridgeDossier.snapshot.id);

    const impact = await screen.findByRole('region', {
      name: 'Impact: what requires this target',
    });
    const exposure = screen.getByRole('region', {
      name: 'Exposure: what this target requires',
    });
    expect(impact).toHaveTextContent('Dependent → target.');
    expect(impact).toHaveTextContent(
      'each count is an upper bound over declared dependencies',
    );
    expect(exposure).toHaveTextContent('Target → dependency.');
    // The two directions hold different entities, and neither holds the other's.
    expect(
      items(within(impact).getByRole('list', { name: 'Direct dependents' })),
    ).toEqual(['component:default/l2', 'component:default/l6']);
    expect(
      items(within(exposure).getByRole('list', { name: 'Direct dependencies' })),
    ).toEqual(['component:default/r1']);
    expect(exposure).not.toHaveTextContent('component:default/l2');
    expect(impact).not.toHaveTextContent('component:default/r1');
    // The exposure is not a blast radius: the words of the upper bound stay with the impact.
    expect(exposure).not.toHaveTextContent(/blast radius/i);
    // A connectivity label is worded as connectivity.
    expect(
      screen.getByTestId('target-dossier-label-cluster-coupling'),
    ).toHaveTextContent('Island of the declared graph, direction dropped');
  });

  it('caps every long list and says how many entries are not shown', async () => {
    server.use(dossierService(largeDossier, ''));

    await render(largeDossier.target.ref, largeDossier.snapshot.id);

    await screen.findByRole('heading', {
      name: `Dossier of ${largeDossier.target.name}`,
    });
    const impact = section('impact');
    const { transitive, direct } = largeDossier.impact;
    expect(impact.getByText(`Blast radius: ${transitive.count}`)).toBeInTheDocument();
    expect(transitive.count).toBeGreaterThan(6000);
    expect(
      within(
        impact.getByRole('table', { name: 'Transitive dependents' }),
      ).getAllByRole('rowheader'),
    ).toHaveLength(10);
    expect(impact.getByText(`${transitive.count - 10} more not shown.`)).toBeInTheDocument();
    expect(impact.getByText(`${direct.count - 10} more not shown.`)).toBeInTheDocument();
    // The whole panel stays small whatever the size of the blast radius.
    expect(
      within(screen.getByTestId('target-dossier-panel')).getAllByRole('listitem')
        .length,
    ).toBeLessThan(120);
    expect(screen.getAllByTestId('target-not-shown').length).toBeGreaterThan(5);
  });

  // Spec topology-visualization, "Link to Catalog Graph".
  it('Link from the dossier panel', async () => {
    server.use(dossierService(diamondDossier, ''));

    await render('component:default/d', diamondDossier.snapshot.id);

    const graph = await screen.findByRole('link', {
      name: 'Catalog Graph rooted at this entity',
    });
    const href = new URL(graph.getAttribute('href')!, 'http://backstage.test');
    expect(href.pathname).toBe('/catalog-graph');
    expect(href.searchParams.getAll('rootEntityRefs[]')).toEqual([
      'component:default/d',
    ]);
    expect(
      screen.getByRole('link', { name: 'Catalog entity page' }),
    ).toHaveAttribute('href', '/catalog/default/component/d');
  });

  it('says that Catalog Graph is not installed where the application has no such page', async () => {
    server.use(dossierService(diamondDossier, ''));

    await render('component:default/d', diamondDossier.snapshot.id, {
      catalogGraph: false,
    });

    expect(
      await screen.findByText(
        'Catalog Graph is not installed in this application: no link to it.',
      ),
    ).toBeInTheDocument();
    expect(screen.queryByRole('link', { name: /Catalog Graph/ })).toBeNull();
  });

  // Spec topology-visualization, "API text never rendered as HTML".
  describe('API text never rendered as HTML', () => {
    const markup = '<img src=x onerror=alert(1)>';

    it('Markup in an entity title', async () => {
      const [first, ...rest] = dbDossier.why;
      server.use(
        dossierService(
          {
            ...dbDossier,
            target: { ...dbDossier.target, title: markup, owner: markup },
            why: [
              {
                ...first,
                label: { ...first.label, displayText: markup, rule: markup },
              },
              ...rest,
            ],
            questions: [{ ...dbDossier.questions[0], text: markup }],
            unknowns: [{ ...dbDossier.unknowns[0], text: markup }],
            confidence: { ...dbDossier.confidence, meaning: markup },
          },
          '',
        ),
      );

      await render('resource:default/db', dbDossier.snapshot.id);

      expect(
        await screen.findByRole('heading', { name: `Dossier of ${markup}` }),
      ).toBeInTheDocument();
      // The literal characters wherever the API text goes: the owner, the label and its
      // rule, the question, the unknown, the meaning of the confidence.
      expect(screen.getAllByText('Declared owner')[0].closest('div')).toHaveTextContent(
        markup,
      );
      const label = within(screen.getByTestId('target-dossier-label-potential-spof'));
      expect(label.getAllByText(markup)).toHaveLength(2);
      expect(items(section('questions').getByRole('list'))).toEqual([markup]);
      expect(items(section('unknowns').getByRole('list'))).toEqual([markup]);
      expect(section('confidence').getByText(markup)).toBeInTheDocument();
      // And no element made from them.
      expect(document.querySelector('img')).toBeNull();
      expect(document.querySelector('[onerror]')).toBeNull();
    });

    it('Script link in a Markdown dossier', async () => {
      const hostile = `${dbMarkdown}\n[click me](javascript:alert(1))\n<a href="javascript:alert(2)">x</a>\n<script>alert(3)</script>\n`;
      const seen: Seen[] = [];
      server.use(dossierService(dbDossier, hostile, seen));
      await render('resource:default/db', dbDossier.snapshot.id);

      await userEvent.click(
        await screen.findByRole('button', { name: 'Show the Markdown form' }),
      );

      const source = await screen.findByLabelText('The dossier as Markdown source');
      // The Markdown of the API, whole, as characters.
      expect(source.textContent).toBe(hostile);
      expect(source).toHaveTextContent('[click me](javascript:alert(1))');
      expect(source.children).toHaveLength(0);
      expect(Object.fromEntries(seen.at(-1)!.url.searchParams)).toEqual({
        ref: 'resource:default/db',
        snapshot: dbDossier.snapshot.id,
        format: 'md',
      });
      // Nothing with that address can be followed, and nothing of it became an element.
      const addresses = Array.from(document.querySelectorAll('a')).map(
        link => link.getAttribute('href') ?? '',
      );
      expect(addresses.length).toBeGreaterThan(0);
      expect(addresses.filter(href => !href.startsWith('/'))).toEqual([]);
      expect(document.querySelector('script')).toBeNull();

      await userEvent.click(
        screen.getByRole('button', { name: 'Hide the Markdown form' }),
      );
      expect(screen.queryByLabelText('The dossier as Markdown source')).toBeNull();
    });

    it('builds no link from a ref that is not an entity ref', async () => {
      // Written in two pieces: the linter refuses a script address in one.
      const scriptAddress = ['java', 'script:alert(1)//x'].join('');
      server.use(
        dossierService(
          {
            ...diamondDossier,
            target: { ...diamondDossier.target, ref: scriptAddress },
          },
          '',
        ),
      );

      await render('component:default/d', diamondDossier.snapshot.id);

      await screen.findByRole('heading', { name: 'Dossier of d' });
      expect(screen.queryByRole('link', { name: 'Catalog entity page' })).toBeNull();
      for (const link of screen.getAllByRole('link')) {
        expect(link.getAttribute('href')).toMatch(/^\/(target|catalog-graph)/);
      }
    });
  });

  // Spec topology-visualization, "Behaviour when the API is unavailable or unauthorized".
  describe('when the API refuses or cannot be reached', () => {
    it('Unauthorized', async () => {
      server.use(replay('/dossier', () => problem(unauthorized)));

      await render('resource:default/db', dbDossier.snapshot.id);

      const alert = await screen.findByRole('alert');
      expect(alert).toHaveTextContent('Access was refused');
      expect(alert).toHaveTextContent('Sign in to Backstage');
      expect(screen.queryByTestId('target-dossier-impact')).toBeNull();
    });

    it('Service down, then Retry succeeds', async () => {
      let up = false;
      server.use(
        replay('/dossier', () => (up ? dbDossier : HttpResponse.error())),
      );
      await render('resource:default/db', dbDossier.snapshot.id);

      const alert = await screen.findByRole('alert');
      expect(alert).toHaveTextContent('TARGET is unavailable');
      expect(screen.queryByTestId('target-dossier-impact')).toBeNull();

      up = true;
      await userEvent.click(within(alert).getByRole('button', { name: 'Retry' }));

      expect(await screen.findByTestId('target-dossier-impact')).toBeInTheDocument();
      expect(screen.queryByRole('alert')).toBeNull();
    });

    it('shows the problem of an entity the snapshot does not hold, as text', async () => {
      server.use(
        replay('/dossier', () =>
          problem({ ...notFound, detail: '<b>component:default/nope</b> is not an entity' }),
        ),
      );

      await render('component:default/nope', dbDossier.snapshot.id);

      const alert = await screen.findByRole('alert');
      expect(alert).toHaveTextContent(
        '<b>component:default/nope</b> is not an entity',
      );
      expect(alert.querySelector('b')).toBeNull();
    });
  });
});
