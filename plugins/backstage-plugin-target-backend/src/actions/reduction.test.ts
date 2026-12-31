import { misplaced } from '../__testUtils__/partOf';
import {
  BUDGET,
  cutList,
  cutLists,
  sizeOf,
  withinBudget,
  type Cut,
} from './reduction';

const names = (count: number) =>
  Array.from({ length: count }, (_, index) => `name-${index}`);

describe('the cut of whole lists', () => {
  const whole = {
    count: 3,
    entities: names(3),
    nested: [
      { ref: 'a', providers: names(4) },
      { ref: 'b', providers: names(1) },
      { ref: 'c', providers: names(5) },
    ],
    nothing: null,
  };

  it('keeps the beginning of each list and records its path, what is left and the total', () => {
    const cut: Cut[] = [];

    const kept = cutLists(whole, 2, 'data', cut);

    expect(kept).toEqual({
      count: 3,
      entities: names(2),
      nested: [
        { ref: 'a', providers: names(2) },
        { ref: 'b', providers: names(1) },
      ],
      nothing: null,
    });
    expect(cut).toEqual([
      { path: 'data.entities', returned: 2, total: 3 },
      { path: 'data.nested', returned: 2, total: 3 },
      { path: 'data.nested[0].providers', returned: 2, total: 4 },
    ]);
  });

  it('keeps every value at its place in the source, and changes nothing of the source', () => {
    const before = JSON.stringify(whole);

    for (const limit of [1, 2, 3, 100]) {
      expect(misplaced(cutLists(whole, limit, 'data', []), whole)).toEqual([]);
    }

    expect(JSON.stringify(whole)).toBe(before);
  });

  it('records nothing for a list that holds exactly the limit', () => {
    const cut: Cut[] = [];

    expect(cutLists(names(2), 2, 'data', cut)).toEqual(names(2));
    expect(cut).toEqual([]);
  });

  // The service gives 93 beside a list of 10: that list is a part, and its length is no total.
  it('cuts one list alone, and leaves those the service shortened under their own count', () => {
    const surfaces = Array.from({ length: 12 }, (_, index) => ({
      api: `api-${index}`,
      consumers: { count: 93, entities: names(10) },
    }));
    const cut: Cut[] = [];

    const kept = cutList(surfaces, 5, 'surfaces.apis', cut);

    expect(kept).toEqual(surfaces.slice(0, 5));
    expect(kept[0].consumers).toEqual({ count: 93, entities: names(10) });
    expect(cut).toEqual([{ path: 'surfaces.apis', returned: 5, total: 12 }]);
  });
});

// Spec "Budget of an answer".
describe('the budget', () => {
  /** A document of exactly `size` characters once the limit and the cuts are in it. */
  function documentOf(size: number, limit: object) {
    const empty = { data: '', ...limit };
    return { data: 'x'.repeat(size - sizeOf(empty)) };
  }

  it('is 30,000 characters of compact JSON', () => {
    expect(BUDGET).toBe(30_000);
    expect(sizeOf({ a: [1, 'é'] })).toBe('{"a":[1,"é"]}'.length);
  });

  it('passes an answer of exactly the budget, with what the plugin adds to it', async () => {
    const added = {
      listLimit: { parameter: 'listLimit', applied: 10, loweredByBudget: false },
      cut: [],
    };
    const attempt = jest.fn(async () => ({
      output: documentOf(BUDGET, added),
      cut: [],
    }));

    const fitted = await withinBudget(attempt, {
      parameter: 'listLimit',
      asked: 10,
    });

    expect(attempt).toHaveBeenCalledTimes(1);
    expect(fitted).toEqual({
      output: { data: expect.any(String), ...added },
    });
    expect(sizeOf((fitted as { output: object }).output)).toBe(30_000);
  });

  it('asks for half of an answer one character over', async () => {
    const added = {
      listLimit: { parameter: 'listLimit', applied: 10, loweredByBudget: false },
      cut: [],
    };
    const attempt = jest.fn(async (limit: number) => ({
      output:
        limit === 10 ? documentOf(BUDGET + 1, added) : { data: 'fits' },
      cut: [{ path: 'data.list', returned: limit, total: 70 }],
    }));

    // The record of a cut counts too: without it the first answer is one over.
    const fitted = await withinBudget(attempt, {
      parameter: 'listLimit',
      asked: 10,
    });

    expect(attempt.mock.calls).toEqual([[10], [5]]);
    expect(fitted).toEqual({
      output: {
        data: 'fits',
        listLimit: { parameter: 'listLimit', applied: 5, loweredByBudget: true },
        cut: [{ path: 'data.list', returned: 5, total: 70 }],
      },
    });
  });

  it.each([
    [100, [100, 50, 25, 12, 6, 3, 1]],
    [25, [25, 12, 6, 3, 1]],
    [1, [1]],
  ])(
    'ends at 1 from %d, and says the size of what does not fit',
    async (asked, limits) => {
      const attempt = jest.fn(async (limit: number) => ({
        output: { data: 'x'.repeat(BUDGET + limit) },
        cut: [],
      }));

      const fitted = await withinBudget(attempt, { parameter: 'limit', asked });

      expect(attempt.mock.calls.flat()).toEqual(limits);
      expect(fitted).toEqual({ size: expect.any(Number) });
      expect((fitted as { size: number }).size).toBeGreaterThan(BUDGET);
    },
  );

  it('gives an answer without a limit as it is, or its size', async () => {
    const output = { data: 'x'.repeat(BUDGET - '{"data":""}'.length) };
    const one = { data: `${output.data}x` };

    await expect(
      withinBudget(async () => ({ output, cut: [] })),
    ).resolves.toEqual({ output });
    await expect(
      withinBudget(async () => ({ output: one, cut: [] })),
    ).resolves.toEqual({ size: 30_001 });
  });
});
