import { misplaced } from '../__testUtils__/partOf';
import { recorded, tools } from '../__testUtils__/tools';

const SOURCE = recorded('shared-database/coverage');

/** What stands at a path such as `data.findings[0].findings`. */
function at(document: any, path: string): any {
  return path
    .split(/[.[\]]+/)
    .filter(Boolean)
    .reduce((value, name) => value[name], document);
}

describe('get-coverage', () => {
  it('cuts each list, keeps every value at its place and gives the exact totals', async () => {
    const { call, client } = tools(() => SOURCE);

    const { cut, listLimit, ...answer } = await call('get-coverage', {
      listLimit: 2,
    });

    expect(client.mock.calls).toEqual([
      ['/api/v1/coverage', { snapshot: undefined }],
    ]);
    expect(misplaced(answer, SOURCE)).toEqual([]);
    expect(answer.analysis).toEqual(SOURCE.analysis);
    expect(listLimit).toEqual({
      parameter: 'listLimit',
      applied: 2,
      loweredByBudget: false,
    });
    expect(cut.length).toBeGreaterThan(0);
    for (const { path, returned, total } of cut) {
      expect(total).toBe(at(SOURCE, path).length);
      expect(returned).toBe(at(answer, path).length);
    }
  });

  it('gives the whole document when no list is longer than the limit', async () => {
    const { call } = tools(() => SOURCE);

    const { cut, listLimit, ...answer } = await call('get-coverage', {
      listLimit: 100,
    });

    expect(answer).toEqual(SOURCE);
    expect(cut).toEqual([]);
    expect(listLimit.loweredByBudget).toBe(false);
  });
});
