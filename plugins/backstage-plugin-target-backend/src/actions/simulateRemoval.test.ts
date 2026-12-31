import { misplaced } from '../__testUtils__/partOf';
import { at, documented, recorded, tools } from '../__testUtils__/tools';
import { sizeOf } from './reduction';

const ROUTE = '/api/v1/whatif';
const REF = 'resource:default/db';
const EDGE = 'component:default/r4 technical component:default/r5';

const refs = (count: number) =>
  Array.from({ length: count }, (_, index) => `api:default/api-${index}`);
const edges = (count: number) =>
  refs(count).map(ref => `${ref} technical component:default/r5`);

describe('simulate-removal', () => {
  it.each([
    [recorded('shared-database/whatif-db'), { remove: [REF] }],
    [
      recorded('bridge/whatif-l1-r3-edge'),
      {
        remove: ['component:default/l1', 'component:default/r3'],
        removeEdge: [EDGE],
      },
    ],
  ])('gives the document of the route when no list is longer than the limit', async (source, input) => {
    const { call, client } = tools(() => source);

    const { cut, listLimit, ...answer } = await call('simulate-removal', input);

    expect(client.mock.calls).toEqual([[ROUTE, input]]);
    expect(answer).toEqual(source);
    expect(cut).toEqual([]);
    expect(listLimit).toEqual({
      parameter: 'listLimit',
      applied: 10,
      loweredByBudget: false,
    });
  });

  // The service gives a sample of the members of a group, and their number beside it.
  it('gives as the total of a list its whole size, never that of a sample', async () => {
    const source = recorded('bridge/whatif-l1-r3-edge');
    const { call } = tools(() => source);

    const { cut, listLimit: _, ...answer } = await call('simulate-removal', {
      removeEdge: [EDGE],
      listLimit: 2,
    });

    expect(misplaced(answer, source)).toEqual([]);
    const members = 'data.islands.changed[0].members';
    expect(at(source, members).total).toBe(12);
    expect(at(source, members).sample).toHaveLength(10);
    expect(cut).toContainEqual({
      path: `${members}.sample`,
      returned: 2,
      total: 12,
    });
    expect(cut).toContainEqual({
      path: 'data.impact.direct',
      returned: 2,
      total: 4,
    });
    for (const { path, returned } of cut) {
      expect(at(answer, path)).toHaveLength(returned);
    }
  });

  it('halves the limit until a wide removal is under the budget, in one request', async () => {
    const source = recorded('shared-database/whatif-db');
    const { call, client } = tools(() => ({
      ...source,
      data: {
        ...source.data,
        impact: { ...source.data.impact, count: 900, direct: refs(900) },
        blastRadius: {
          ...source.data.blastRadius,
          changed: refs(900).map(ref => ({
            ref: ref.padEnd(400, 'x'),
            before: 2,
            after: 1,
          })),
        },
      },
    }));

    const answer = await call('simulate-removal', {
      remove: [REF],
      listLimit: 100,
    });

    expect(client).toHaveBeenCalledTimes(1);
    expect(answer.listLimit).toEqual({
      parameter: 'listLimit',
      applied: 50,
      loweredByBudget: true,
    });
    expect(answer.data.impact.count).toBe(900);
    expect(answer.cut).toContainEqual({
      path: 'data.impact.direct',
      returned: 50,
      total: 900,
    });
    expect(sizeOf(answer)).toBeLessThanOrEqual(30_000);
  });

  // Spec "Strict parameters", then the rule on the two together.
  it.each([
    ['remove', {}],
    ['removeEdge', { listLimit: 5 }],
    ['remove', { remove: [] }],
    ['remove', { remove: ['payments'] }],
    ['remove', { remove: REF }],
    ['remove', { remove: refs(51) }],
    ['removeEdge', { remove: refs(26), removeEdge: edges(25) }],
    ['removeEdge', { removeEdge: [REF] }],
    ['removeEdge', { removeEdge: ['a technical b'] }],
    ['listLimit', { remove: [REF], listLimit: 0 }],
    ['recomputeBetweenness', { remove: [REF], recomputeBetweenness: true }],
  ])('Invalid values: %s %#', async (parameter, input) => {
    const { call, client } = tools(() => ({}));

    await expect(call('simulate-removal', input)).rejects.toThrow(
      new RegExp(`Refine the call: .*\`${parameter}\``),
    );

    expect(client).not.toHaveBeenCalled();
  });

  it('takes as many removals as the service', async () => {
    const source = recorded('shared-database/whatif-db');
    const { call, client } = tools(() => source);

    await call('simulate-removal', { remove: refs(25), removeEdge: edges(25) });

    expect(client).toHaveBeenCalledTimes(1);
    expect(documented(ROUTE, 'remove').maxItems).toBe(50);
    expect(documented(ROUTE, 'removeEdge').maxItems).toBe(50);
  });

  it('says that the transitive list leaves the direct ones out', async () => {
    const { impact } = recorded('shared-database/whatif-db').data;
    expect(impact.direct.length).toBeGreaterThan(0);
    expect(impact.transitive.length).toBeGreaterThan(0);
    expect(impact.count).toBe(impact.direct.length + impact.transitive.length);

    expect(await tools(() => ({})).description('simulate-removal')).toContain(
      '`transitive` leaves the `direct` ones out, and `impact.count` counts both',
    );
  });

  // Spec "Descriptions carry the reading rules".
  it('Reading rules present', async () => {
    const words = await tools(() => ({})).description('simulate-removal');

    expect(words).toContain('Nothing is removed anywhere and nothing is executed');
    expect(words).toContain('It is not a forecast of an outage');
    expect(words).toContain(
      'Every count is an upper bound over declared dependencies',
    );
  });
});
