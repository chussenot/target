import {
  registerMswTestHooks,
  renderInTestApp,
} from '@backstage/frontend-test-utils';
import { fireEvent, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { setupServer } from 'msw/node';
import whatIfMore from '../../../__testUtils__/recorded/bridge/whatif-l1-r3-edge.json';
import whatIf from '../../../__testUtils__/recorded/bridge/whatif-l1.json';
import whatIfLibrary from '../../../__testUtils__/recorded/library-pass-through/whatif-db.json';
import notInProjection from '../../../__testUtils__/recorded/problems/not-in-projection.json';
import snapshotNotHeld from '../../../__testUtils__/recorded/problems/snapshot-not-held.json';
import { problem, replay, testApi, type Seen } from '../../../__testUtils__/api';
import { NOTHING_MODIFIED, WhatIfSection } from './WhatIfSection';

const target = 'component:default/l1';
const snapshot = whatIf.snapshot.id;

const render = (onStale: () => void = () => {}) =>
  renderInTestApp(
    <WhatIfSection target={target} snapshot={snapshot} onStale={onStale} />,
    { apis: [testApi()] },
  );

const add = async (kind: 'entity' | 'edge', value: string) => {
  const field = screen.getByRole('textbox', {
    name:
      kind === 'entity'
        ? /^Also remove an entity/
        : /^Also remove a declared dependency edge/,
  });
  fireEvent.change(field, { target: { value } });
  await userEvent.click(screen.getByRole('button', { name: `Add the ${kind}` }));
};

const removals = () =>
  within(screen.getByRole('list', { name: 'Removals' }))
    .getAllByRole('listitem')
    .map(item => item.textContent?.replace(/\s*Take out$/, ''));

describe('WhatIfSection', () => {
  const server = setupServer();
  registerMswTestHooks(server);

  it('says that nothing is modified before anything is asked, and asks nothing by itself', async () => {
    const seen: Seen[] = [];
    server.use(replay('/whatif', whatIf, seen));

    await render();

    expect(screen.getByTestId('target-whatif')).toHaveTextContent(NOTHING_MODIFIED);
    expect(NOTHING_MODIFIED).toMatch(/^Nothing was modified/);
    expect(removals()).toEqual([`Entity ${target} (the selected target)`]);
    expect(screen.getByTestId('target-whatif-count')).toHaveTextContent(
      '1 of at most 50 removals',
    );
    expect(screen.queryByTestId('target-whatif-result')).toBeNull();
    expect(seen).toEqual([]);
  });

  it('removes further entities and edges with the target, as repeated GET parameters', async () => {
    const seen: Seen[] = [];
    server.use(replay('/whatif', whatIfMore, seen));
    await render();
    const edge = 'component:default/r4 technical component:default/r5';

    await add('entity', 'component:default/r3');
    await add('edge', edge);

    expect(removals()).toEqual([
      `Entity ${target} (the selected target)`,
      'Entity component:default/r3',
      `Declared dependency edge ${edge}`,
    ]);
    expect(seen).toEqual([]);

    await userEvent.click(screen.getByRole('button', { name: 'Run the what-if' }));

    const result = within(await screen.findByTestId('target-whatif-result'));
    const [request] = seen;
    expect(request.method).toBe('GET');
    expect(request.url.searchParams.getAll('remove')).toEqual([
      target,
      'component:default/r3',
    ]);
    expect(request.url.searchParams.getAll('removeEdge')).toEqual([edge]);
    expect(request.url.searchParams.get('snapshot')).toBe(snapshot);
    expect(
      result.getByText(
        new RegExp(
          `^Removed: 2 entities and 1 declared dependency edge asked for, and with them the ${whatIfMore.data.removed.edgesOfRemovedNodes} declared dependency edges of the removed entities\\.$`,
        ),
      ),
    ).toBeInTheDocument();

    // Taking a removal out drops the result, which was computed with it.
    await userEvent.click(
      screen.getByRole('button', {
        name: 'Take component:default/r3 out of the removals',
      }),
    );
    expect(screen.queryByTestId('target-whatif-result')).toBeNull();
    expect(removals()).toHaveLength(2);
    expect(seen).toHaveLength(1);
  });

  // Spec topology-visualization, "What-if from the selected target".
  it('Removal limit', async () => {
    const seen: Seen[] = [];
    server.use(replay('/whatif', whatIf, seen));
    await render();
    for (let n = 1; n < 50; n++) {
      await add('entity', `component:default/n${n}`);
    }
    expect(removals()).toHaveLength(50);
    expect(screen.getByTestId('target-whatif-count')).toHaveTextContent(
      '50 of at most 50 removals',
    );
    expect(screen.queryByTestId('target-whatif-refusal')).toBeNull();

    await add('entity', 'component:default/one-more');

    expect(screen.getByTestId('target-whatif-refusal')).toHaveTextContent(
      'A what-if takes at most 50 removals, entities and edges together: this one was not added.',
    );
    expect(removals()).toHaveLength(50);
    // An edge is refused as well: the limit counts both together.
    await add('edge', 'component:default/a technical component:default/b');
    expect(screen.getByTestId('target-whatif-refusal')).toHaveTextContent(
      'at most 50 removals',
    );
    expect(removals()).toHaveLength(50);
    expect(seen).toEqual([]);
  }, 30_000);

  it('says the connected components in words of connectivity, and qualifies every blast radius', async () => {
    server.use(replay('/whatif', whatIf));
    await render();

    await userEvent.click(screen.getByRole('button', { name: 'Run the what-if' }));

    const result = await screen.findByTestId('target-whatif-result');
    expect(
      within(result).getByRole('heading', {
        name: 'Connected components of the declared graph, direction dropped',
      }),
    ).toBeInTheDocument();
    expect(
      within(
        within(result).getByRole('list', { name: 'Connected components that change' }),
      ).getByRole('listitem'),
    ).toHaveTextContent(
      'island:component:default/l1: 12 nodes before, 1 of them removed; after, 2 components (nodes in each: 6, 5).',
    );
    expect(
      within(result).getByRole('heading', {
        name: 'Blast radius of the entities that stay, upper bound over declared dependencies',
      }),
    ).toBeInTheDocument();
    expect(
      within(
        within(result).getByRole('table', {
          name: 'Blast radius of the entities that stay',
        }),
      ).getByRole('row', { name: 'component:default/r1 6 0' }),
    ).toBeInTheDocument();
    expect(
      within(
        within(result).getByRole('list', { name: 'Labels that change' }),
      ).getAllByRole('listitem')[0],
    ).toHaveTextContent('component:default/r1: no longer cluster-coupling');
    expect(result).toHaveTextContent(whatIf.data.betweenness.note);
    // Connectivity is never worded as something that travels.
    expect(result.textContent).not.toMatch(/propagat|spreads?\b|cascade/i);
    expect(result.textContent).not.toMatch(/redundan|alternative path|fall-?back/i);
  });

  // Spec graph-analytics, "Islands": masked nodes marked. svc requires lib requires db, and
  // lib has an excluded type: it is a node of the component, counted in its size, and said.
  it('marks the entities of an excluded type in a connected component, and says the sizes count them', async () => {
    server.use(replay('/whatif', whatIfLibrary));
    await renderInTestApp(
      <WhatIfSection
        target="resource:default/db"
        snapshot={whatIfLibrary.snapshot.id}
        onStale={() => {}}
      />,
      { apis: [testApi()] },
    );

    await userEvent.click(screen.getByRole('button', { name: 'Run the what-if' }));

    const result = await screen.findByTestId('target-whatif-result');
    expect(
      within(
        within(result).getByRole('list', { name: 'Connected components that change' }),
      ).getByRole('listitem'),
    ).toHaveTextContent(
      'island:api:default/mixed-api: 4 nodes before, 1 of them of an excluded type (component:default/lib), 1 of them removed; after, 1 component (nodes in each: 3 (1 of an excluded type)).',
    );
    expect(result).toHaveTextContent(
      'A connected component counts every node of it, entities of an excluded type included.',
    );
  });

  it('shows why the API refused a removal, as text, and keeps the removals', async () => {
    server.use(replay('/whatif', () => problem(notInProjection)));
    await render();
    await add('entity', 'group:default/team-data');

    await userEvent.click(screen.getByRole('button', { name: 'Run the what-if' }));

    const alert = await screen.findByRole('alert');
    expect(alert).toHaveTextContent('The request was refused');
    expect(alert).toHaveTextContent('the entity is not in the dependency projection');
    expect(screen.queryByTestId('target-whatif-result')).toBeNull();
    expect(removals()).toHaveLength(2);
  });

  it('offers a reload when the snapshot is no longer held', async () => {
    const onStale = jest.fn();
    server.use(replay('/whatif', () => problem(snapshotNotHeld)));
    await render(onStale);

    await userEvent.click(screen.getByRole('button', { name: 'Run the what-if' }));
    await userEvent.click(
      await screen.findByRole('button', { name: 'Reload on the current snapshot' }),
    );

    expect(onStale).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId('target-whatif-result')).toBeNull();
  });
});
