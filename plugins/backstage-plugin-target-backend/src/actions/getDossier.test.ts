import { misplaced } from '../__testUtils__/partOf';
import { recorded, tools } from '../__testUtils__/tools';
import { sizeOf } from './reduction';

const ROUTE = '/api/v1/dossier';
const REF = 'resource:default/db';
const SOURCE = recorded('shared-database/dossier-db');

const refs = (count: number) =>
  Array.from({ length: count }, (_, index) => `api:default/api-${index}`);

/**
 * The route on a target with 93 transitive dependents that provides 40 APIs, each with 57
 * consumers: the service shortens the lists that stand beside a count, and gives the APIs whole.
 */
function large(_route: string, { listLimit }: { listLimit: number }) {
  const entity = SOURCE.impact.transitive.entities[0];
  const listed = (count: number) => ({
    count,
    entities: Array(Math.min(count, listLimit)).fill(entity),
  });
  return {
    ...SOURCE,
    impact: { ...SOURCE.impact, transitive: listed(93) },
    surfaces: {
      ...SOURCE.surfaces,
      apis: refs(40).map(api => ({ api, consumers: listed(57) })),
      resources: Array(30).fill(SOURCE.surfaces.resources[0] ?? {}),
    },
  };
}

describe('get-dossier', () => {
  it('gives the document of the route, without the fields its description names', async () => {
    const { call, client, description } = tools(() => SOURCE);

    const { cut, listLimit, ...answer } = await call('get-dossier', {
      ref: REF,
    });

    expect(client.mock.calls).toEqual([[ROUTE, { ref: REF, listLimit: 10 }]]);
    expect(misplaced(answer, SOURCE)).toEqual([]);
    const without = ({ parts, ids, ...kept }: any) => {
      expect(parts).toBeDefined();
      expect(ids).toBeDefined();
      return kept;
    };
    expect(answer).toEqual({
      ...SOURCE,
      questions: SOURCE.questions.map(without),
      unknowns: SOURCE.unknowns.map(without),
    });
    expect(Object.keys(answer)).toEqual(Object.keys(SOURCE));
    expect(listLimit.loweredByBudget).toBe(false);
    expect(cut).toEqual([]);
    expect(await description('get-dossier')).toContain(
      'Always left out: `parts` and `ids`',
    );
  });

  it('keeps the wording of the service', async () => {
    const words = JSON.stringify(
      await tools(() => SOURCE).call('get-dossier', { ref: REF }),
    );

    expect(words).toContain('upper bound over declared dependencies');
    expect(words).toContain('Potential SPOF');
    for (const { text } of [...SOURCE.questions, ...SOURCE.unknowns]) {
      expect(words).toContain(JSON.stringify(text));
    }
  });

  // Spec "Nothing cut silently".
  it('List the service shortened', async () => {
    const { call } = tools(large);

    const { impact, surfaces, cut } = await call('get-dossier', {
      ref: REF,
      listLimit: 2,
    });

    expect(impact.transitive.count).toBe(93);
    expect(impact.transitive.entities).toHaveLength(2);
    expect(surfaces.apis).toHaveLength(2);
    expect(surfaces.apis[0].consumers.count).toBe(57);
    expect(surfaces.resources).toHaveLength(2);
    // The only totals the plugin gives are those of the two lists it held whole.
    expect(cut).toEqual([
      { path: 'surfaces.apis', returned: 2, total: 40 },
      { path: 'surfaces.resources', returned: 2, total: 30 },
    ]);
  });

  it('asks the route again with half of the limit until the answer is under the budget', async () => {
    const { call, client, logger } = tools(large);

    const answer = await call('get-dossier', { ref: REF, listLimit: 100 });

    const limits = client.mock.calls.map(([, { listLimit }]) => listLimit);
    expect(limits).toEqual([100, 50, 25, 12, 6].slice(0, limits.length));
    expect(limits.length).toBeGreaterThan(2);
    const applied = limits[limits.length - 1];
    expect(answer.listLimit).toEqual({
      parameter: 'listLimit',
      applied,
      loweredByBudget: true,
    });
    expect(answer.cut).toEqual([
      { path: 'surfaces.apis', returned: applied, total: 40 },
      { path: 'surfaces.resources', returned: applied, total: 30 },
    ]);
    expect(answer.impact.transitive.count).toBe(93);
    expect(sizeOf(answer)).toBeLessThanOrEqual(30_000);
    expect(logger.info).toHaveBeenCalledTimes(1);
  });

  // The largest hub of `generated-large` holds more in its unknowns than a tool gives (ADR 0033).
  it('withholds a dossier over the budget at `listLimit` 1, and names the tools that still answer', async () => {
    const { call, client, logger } = tools(() => ({
      ...SOURCE,
      unknowns: [{ ...SOURCE.unknowns[0], text: 'x'.repeat(31_000) }],
    }));

    const refusal = await call('get-dossier', { ref: REF }).catch(
      (error: Error) => error,
    );

    expect(refusal.name).toBe('InputError');
    expect(refusal.message).toMatch(/its answer holds 3\d{4} characters at its smallest/);
    expect(refusal.message).toContain(
      'the route `GET /api/v1/dossier` of the TARGET service, and from the command `target dossier <ref> --format json`.',
    );
    expect(refusal.message).toContain('`list-targets`');
    expect(refusal.message).toContain('`get-neighbourhood`');
    expect(refusal.message).not.toContain(REF);
    expect(client.mock.calls.map(([, { listLimit }]) => listLimit)).toEqual([
      10, 5, 2, 1,
    ]);
    expect(logger.warn).toHaveBeenCalledWith(
      'TARGET action failed',
      expect.objectContaining({ reason: 'over-budget' }),
    );
  });

  // Spec "Strict parameters".
  it.each([
    ['ref', {}],
    ['ref', { ref: 'payments' }],
    ['ref', { ref: 'resource:db' }],
    ['ref', { ref: 'resource:default/a/b' }],
    ['ref', { ref: `resource:default/${'x'.repeat(500)}` }],
    ['listLimit', { ref: REF, listLimit: 101 }],
    ['format', { ref: REF, format: 'md' }],
  ])('Invalid values: %s %j', async (parameter, input) => {
    const { call, client } = tools(() => SOURCE);

    await expect(call('get-dossier', input)).rejects.toThrow(
      new RegExp(`Refine the call: .*\`${parameter}\``),
    );

    expect(client).not.toHaveBeenCalled();
  });

  // Spec "Descriptions carry the reading rules".
  it('says that a label is declared, what "Potential SPOF" does not say, and what a blast radius is', async () => {
    const words = await tools(() => SOURCE).description('get-dossier');

    expect(words).toContain('A label is structural and declared');
    expect(words).toContain(
      '"Potential SPOF" says nothing of replicas or failover',
    );
    expect(words).toContain(
      'A blast radius is an upper bound over declared dependencies: every one of them is read as required. It is how many entities could be affected, not how many are.',
    );
  });

  it('says that the transitive dependents hold the direct ones', async () => {
    const { direct, transitive } = SOURCE.impact;
    const listed = transitive.entities.map(({ ref }: any) => ref);
    expect(listed).toEqual(expect.arrayContaining(direct.ids));
    expect(listed).toHaveLength(transitive.count);

    expect(await tools(() => SOURCE).description('get-dossier')).toContain(
      '`transitive` holds the `direct` ones too: never add the two.',
    );
  });
});
