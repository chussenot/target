import { misplaced } from '../__testUtils__/partOf';
import { at, documented, recorded, tools } from '../__testUtils__/tools';
import { sizeOf } from './reduction';

const ID = 'tgt-hub-selector-97126965a5';
const REF = 'component:default/hub-selector';
const EDGE = `component:default/w1 technical ${REF}`;

/** What no description of the three may promise, and what each must say. */
async function wordsOf(name: string): Promise<string> {
  const words = await tools(() => ({})).description(name);
  expect(words).toContain('TARGET executes nothing and approves nothing');
  expect(words).toContain('no tool starts, approves or applies anything');
  expect(words).toContain(
    '`supports` or `contradicts` the hypothesis of its proposal, or is `inconclusive`',
  );
  expect(words).toContain('observed once');
  expect(words).toContain('changes no label and no rank');
  return words;
}

describe('list-proposals', () => {
  const ROUTE = '/api/v1/proposals';

  it.each([
    ['of the directory', 'stored/proposals', {}],
    ['of one target', 'stored/proposals-hub-selector', { ref: REF }],
    ['without a proposals directory', 'no-directory/proposals', {}],
    ['of an id that two files hold', 'stored-duplicate/proposals-hub-selector', { ref: REF }],
  ])('gives the document of the route: %s', async (_case, name, input) => {
    const source = recorded(name);
    const { call, client } = tools(() => source);

    const { cut, listLimit, ...answer } = await call('list-proposals', {
      ...input,
      listLimit: 100,
    });

    expect(client.mock.calls).toEqual([[ROUTE, input]]);
    expect(answer).toEqual(source);
    expect(cut).toEqual([]);
    expect(listLimit.loweredByBudget).toBe(false);
  });

  it('says that there is no proposals directory', async () => {
    const { data } = await tools(() =>
      recorded('no-directory/proposals'),
    ).call('list-proposals');

    expect(data.proposals).toEqual([]);
    expect(data.noDirectory).toContain('No proposals directory is configured');
  });

  it('cuts its lists with their exact totals, and leaves the reasons of an unread file', async () => {
    const recordedOne = recorded('stored/proposals');
    const [unread] = recordedOne.data.unread;
    const source = {
      ...recordedOne,
      data: {
        ...recordedOne.data,
        // The service lists ten defects at most, and says when there are more.
        unread: Array(3).fill({
          ...unread,
          reasons: Array(11).fill(unread.reasons[0]),
        }),
      },
    };
    const { call } = tools(() => source);

    const { cut, listLimit: _, ...answer } = await call('list-proposals', {
      listLimit: 1,
    });

    expect(misplaced(answer, source)).toEqual([]);
    expect(answer.data.proposals).toHaveLength(1);
    expect(answer.data.unread[0].reasons).toHaveLength(11);
    expect(cut).toContainEqual({
      path: 'data.proposals',
      returned: 1,
      total: source.data.proposals.length,
    });
    expect(cut).toContainEqual({ path: 'data.unread', returned: 1, total: 3 });
    for (const { path, returned, total } of cut) {
      expect(at(source, path)).toHaveLength(total);
      expect(at(answer, path)).toHaveLength(returned);
    }
  });

  // The service lists the files it left aside up to 1,001, and the last says how many more there are.
  it.each([
    [2_001, 1, ['f2000']],
    [2_001, 3, ['f0', 'f1', 'f2000']],
    // 1,000 files read, and one entry for all those after them.
    [1_001, 3, ['f0', 'f1', 'f1000']],
  ])('gives no total of the unread files it cannot know, and keeps the last: %i, %i', async (length, limit, files) => {
    const recordedOne = recorded('stored/proposals');
    const unread = Array.from({ length }, (_, index) => ({
      file: `f${index}`,
      reasons: [],
    }));
    const { call } = tools(() => ({
      ...recordedOne,
      data: { ...recordedOne.data, unread },
    }));

    const { cut, data } = await call('list-proposals', { listLimit: limit });

    expect(data.unread.map(({ file }: any) => file)).toEqual(files);
    expect(cut.filter(({ path }: any) => path === 'data.unread')).toEqual([
      { path: 'data.unread', returned: limit, atLeast: length },
    ]);
  });

  it('gives the exact total of 1,000 unread files, which the service lists whole', async () => {
    const recordedOne = recorded('stored/proposals');
    const unread = Array(1_000).fill({ file: 'f', reasons: [] });
    const { call } = tools(() => ({
      ...recordedOne,
      data: { ...recordedOne.data, unread },
    }));

    const { cut } = await call('list-proposals', { listLimit: 2 });

    expect(cut).toContainEqual({
      path: 'data.unread',
      returned: 2,
      total: 1_000,
    });
  });

  it.each([
    ['ref', { ref: 'hub-selector' }],
    ['listLimit', { listLimit: 101 }],
    ['id', { id: ID }],
  ])('Invalid values: %s %j', async (parameter, input) => {
    const { call, client } = tools(() => ({}));

    await expect(call('list-proposals', input)).rejects.toThrow(
      new RegExp(`Refine the call: .*\`${parameter}\``),
    );

    expect(client).not.toHaveBeenCalled();
  });

  it('says that a proposal is a file to review, not a run', async () => {
    expect(await wordsOf('list-proposals')).toContain(
      'A proposal is a file to review, not a run',
    );
  });
});

describe('get-proposal', () => {
  const ROUTE = '/api/v1/proposal';

  it.each([
    ['a stored one', 'stored/proposal-complete', { id: ID }],
    ['a draft', 'workload-hints/proposal-hub-selector', { ref: REF }],
    [
      'a draft for one label',
      'workload-hints/proposal-hub-selector-fan-in-hub',
      { ref: REF, label: 'fan-in-hub' },
    ],
    [
      'a refusal',
      'proposal-rows/proposal-pay-api',
      { ref: 'api:default/pay-api', label: 'shared-api' },
    ],
    ['an edge', 'proposal-rows/proposal-pay-api', { edge: EDGE }],
  ])('gives the document of the route whole, and adds nothing: %s', async (_case, name, input) => {
    const source = recorded(name);
    const { call, client } = tools(() => source);

    await expect(call('get-proposal', input)).resolves.toEqual(source);

    expect(client.mock.calls).toEqual([[ROUTE, input]]);
  });

  // Spec "Budget of an answer".
  it('Stored proposal over the budget', async () => {
    const source = recorded('stored/proposal-complete');
    source.data.proposal.description = 'x'.repeat(30_000);
    const { call, client } = tools(() => source);

    const refusal = await call('get-proposal', { id: ID }).catch(
      (error: Error) => error,
    );

    expect(refusal.name).toBe('InputError');
    expect(refusal.message).toContain(`its answer holds ${sizeOf(source)} `);
    expect(refusal.message).toContain(
      'the route `GET /api/v1/proposal` of the TARGET service',
    );
    expect(refusal.message).toContain('`list-proposals`');
    // Nothing of the proposal, not even a part.
    expect(refusal.message).not.toContain('xxx');
    expect(client).toHaveBeenCalledTimes(1);
  });

  it.each([
    ['id', {}],
    ['ref', { snapshot: 'a'.repeat(64) }],
    ['edge', { id: ID, ref: REF }],
    ['id', { ref: REF, edge: EDGE }],
    ['label', { id: ID, label: 'potential-spof' }],
    ['label', { ref: REF, label: 'hub' }],
    ['id', { id: '' }],
    ['id', { id: 'two words' }],
    ['ref', { ref: 'hub-selector' }],
    ['edge', { edge: REF }],
    ['format', { ref: REF, format: 'yaml' }],
  ])('Invalid values: %s %j', async (parameter, input) => {
    const { call, client } = tools(() => ({}));

    await expect(call('get-proposal', input)).rejects.toThrow(
      new RegExp(`Refine the call: .*\`${parameter}\``),
    );

    expect(client).not.toHaveBeenCalled();
  });

  it('offers the labels of the HTTP API', async () => {
    const { client, call } = tools(() =>
      recorded('proposal-rows/proposal-pay-api'),
    );
    const labels: string[] = documented(ROUTE, 'label').enum;

    for (const label of labels) {
      await call('get-proposal', { ref: REF, label });
    }

    expect(client).toHaveBeenCalledTimes(labels.length);
  });

  // Spec "Descriptions carry the reading rules".
  it('Reading rules present', async () => {
    const words = await wordsOf('get-proposal');

    expect(words).toContain('TARGET drafts and never runs an experiment');
    expect(words).toContain('A proposal is a file to review, not a run');
    // The one sentence allowed on the package (CLAUDE.md).
    expect(words).toContain(
      'No tool gives the Litmus package of a complete proposal: exported, run once on kind; not yet run by the operator.',
    );
  });
});

describe('list-results', () => {
  const ROUTE = '/api/v1/results';

  it.each([
    ['two results', 'stored/results-complete'],
    ['none', 'stored/results-incomplete'],
    ['no proposals directory', 'no-directory/results'],
  ])('gives the document of the route, which names no snapshot: %s', async (_case, name) => {
    const source = recorded(name);
    const { call, client } = tools(() => source);

    const { cut, listLimit: _, ...answer } = await call('list-results', {
      proposal: ID,
    });

    expect(client.mock.calls).toEqual([[ROUTE, { proposal: ID }]]);
    expect(answer).toEqual(source);
    expect(answer.snapshot).toBeUndefined();
    expect(cut).toEqual([]);
  });

  it('cuts its lists with their exact totals', async () => {
    const source = recorded('stored/results-complete');
    const { call } = tools(() => source);

    const { cut, listLimit: _, ...answer } = await call('list-results', {
      proposal: ID,
      listLimit: 1,
    });

    expect(misplaced(answer, source)).toEqual([]);
    expect(cut).toContainEqual({
      path: 'data.results',
      returned: 1,
      total: 2,
    });
    for (const { path, returned, total } of cut) {
      expect(at(source, path)).toHaveLength(total);
      expect(at(answer, path)).toHaveLength(returned);
    }
  });

  it.each([
    ['proposal', {}],
    ['proposal', { proposal: '' }],
    ['proposal', { proposal: 'x'.repeat(513) }],
    ['snapshot', { proposal: ID, snapshot: 'a'.repeat(64) }],
  ])('Invalid values: %s %#', async (parameter, input) => {
    const { call, client } = tools(() => ({}));

    await expect(call('list-results', input)).rejects.toThrow(
      new RegExp(`Refine the call: .*\`${parameter}\``),
    );

    expect(client).not.toHaveBeenCalled();
  });

  it('says what a result is not', async () => {
    const words = await wordsOf('list-results');

    expect(words).toContain('not that no experiment was run');
    expect(words).toContain('names no snapshot');
  });
});
