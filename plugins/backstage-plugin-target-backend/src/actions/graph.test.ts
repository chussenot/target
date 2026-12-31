import { documented, recorded, tools } from '../__testUtils__/tools';
import { CLASSES, DIRECTIONS } from './getNeighbourhood';

const NEIGHBOURHOOD = '/api/v1/graph/neighborhood';
const REF = 'component:default/c';

describe('get-neighbourhood', () => {
  const SOURCE = recorded('linear-chain/neighborhood-c');

  it('gives the document of the route whole, and asks for 100 elements', async () => {
    const { call, client } = tools(() => SOURCE);

    const { cut, listLimit, ...answer } = await call('get-neighbourhood', {
      ref: REF,
    });

    expect(client.mock.calls).toEqual([
      [NEIGHBOURHOOD, { ref: REF, depth: 1, direction: 'both', limit: 100 }],
    ]);
    expect(answer).toEqual(SOURCE);
    expect(listLimit).toEqual({
      parameter: 'limit',
      applied: 100,
      loweredByBudget: false,
    });
    expect(cut).toEqual([]);
  });

  it('asks the service for fewer elements over the budget, and never cuts them itself', async () => {
    const node = { ...SOURCE.data.nodes[0], title: 'x'.repeat(700) };
    const { call, client } = tools((_route, { limit }) => ({
      ...SOURCE,
      data: { ...SOURCE.data, nodes: Array(limit).fill(node) },
    }));

    const answer = await call('get-neighbourhood', { ref: REF });

    expect(client.mock.calls.map(([, { limit }]) => limit)).toEqual([
      100, 50, 25,
    ]);
    expect(answer.data.nodes).toHaveLength(25);
    expect(answer.listLimit).toEqual({
      parameter: 'limit',
      applied: 25,
      loweredByBudget: true,
    });
    expect(answer.cut).toEqual([]);
  });

  // R71: a service older than the plugin ignores `limit`.
  it('withholds the answer of a service that does not know the limit', async () => {
    const { call } = tools(() => ({
      ...SOURCE,
      data: { ...SOURCE.data, nodes: Array(500).fill(SOURCE.data.nodes[0]) },
    }));

    await expect(call('get-neighbourhood', { ref: REF })).rejects.toThrow(
      /its answer holds \d+ characters.*`GET \/api\/v1\/graph\/neighborhood` of the TARGET service\.$/,
    );
  });

  // Spec "Strict parameters", then the others of this tool.
  it.each([
    ['depth', { ref: REF, depth: 4 }],
    ['ref', { ref: 'payments' }],
    ['limits', { ref: REF, limits: 5 }],
    ['depth', { ref: REF, depth: 0 }],
    ['direction', { ref: REF, direction: 'up' }],
    ['classes', { ref: REF, classes: ['ownership'] }],
    ['classes', { ref: REF, classes: [] }],
    ['limit', { ref: REF, limit: 101 }],
  ])('Invalid values: %s %j', async (parameter, input) => {
    const { call, client } = tools(() => SOURCE);

    await expect(call('get-neighbourhood', input)).rejects.toThrow(
      new RegExp(`Refine the call: .*\`${parameter}\``),
    );

    expect(client).not.toHaveBeenCalled();
  });

  it('offers the enumerations and the bounds of the HTTP API, or narrower', () => {
    expect([...DIRECTIONS]).toEqual(documented(NEIGHBOURHOOD, 'direction').enum);
    expect([...CLASSES]).toEqual(
      documented(NEIGHBOURHOOD, 'classes').items.enum,
    );
    expect(documented(NEIGHBOURHOOD, 'depth').maximum).toBe(3);
    expect(documented(NEIGHBOURHOOD, 'limit').maximum).toBe(500);
  });

  it('says which way an edge and a failure go', async () => {
    expect(await tools(() => SOURCE).description('get-neighbourhood')).toContain(
      '`source` requires `target`, so that a failure travels from `target` to `source`',
    );
  });

  it('warns that a full answer can hide every dependent', async () => {
    const words = await tools(() => SOURCE).description('get-neighbourhood');

    expect(words).toContain('never conclude that nothing depends on the entity');
    expect(words).toContain('Ask again one direction at a time');
  });
});

describe('find-path', () => {
  const FROM = 'component:default/a';
  const TO = 'component:default/d';

  it.each([
    ['a path', recorded('linear-chain/path-a-d')],
    ['no path', recorded('disconnected/path-a1-b2')],
  ])('gives the document of the route as it is: %s', async (_case, source) => {
    const { call, client } = tools(() => source);

    await expect(call('find-path', { from: FROM, to: TO })).resolves.toEqual(
      source,
    );

    expect(client.mock.calls).toEqual([
      ['/api/v1/graph/path', { from: FROM, to: TO }],
    ]);
  });

  it('says which way a chain and a failure go', async () => {
    expect(await tools(() => ({})).description('find-path')).toContain(
      'one shortest chain from `from` to `to`, each requiring the next, and `edgeIds`. A failure would travel the other way, from `to` to `from`.',
    );
  });

  it('never shortens a path: one over the budget is withheld', async () => {
    const source = recorded('linear-chain/path-a-d');
    const { call, client } = tools(() => ({
      ...source,
      data: { ...source.data, nodes: Array(900).fill(source.data.nodes[0]) },
    }));

    await expect(call('find-path', { from: FROM, to: TO })).rejects.toThrow(
      /its answer holds \d+ characters.*`GET \/api\/v1\/graph\/path`/,
    );

    expect(client).toHaveBeenCalledTimes(1);
  });

  it.each([
    ['from', { to: TO }],
    ['to', { from: FROM, to: 'd' }],
    ['direction', { from: FROM, to: TO, direction: 'both' }],
  ])('Invalid values: %s %j', async (parameter, input) => {
    const { call, client } = tools(() => ({}));

    await expect(call('find-path', input)).rejects.toThrow(
      new RegExp(`Refine the call: .*\`${parameter}\``),
    );

    expect(client).not.toHaveBeenCalled();
  });
});
