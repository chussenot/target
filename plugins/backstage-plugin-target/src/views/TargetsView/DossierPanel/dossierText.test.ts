import bridge from '../../../__testUtils__/recorded/bridge/dossier-l1.json';
import large from '../../../__testUtils__/recorded/generated-large/dossier-first.json';
import sharedDatabase from '../../../__testUtils__/recorded/shared-database/dossier-db.json';
import type { Dossier, Evidence } from '../../../api';
import {
  breakdownRows,
  capped,
  clamped,
  confidenceChecks,
  definitionText,
  evidenceFacts,
  sizesText,
  LIST_LIMIT,
  moreNotShown,
  operationText,
  sampleText,
} from './dossierText';

const db = sharedDatabase as Dossier;
const l1 = bridge as Dossier;
const hub = large as unknown as Dossier;

const evidenceOf = (dossier: Dossier, id: string): Evidence =>
  dossier.why.find(why => why.label.id === id)!.label.evidence;

describe('the text of a dossier', () => {
  it('caps a list and says how many it leaves out, by the count of the API', () => {
    expect(capped(['a', 'b', 'c'], 3)).toEqual({ shown: ['a', 'b', 'c'], hidden: 0 });
    expect(capped(['a', 'b', 'c'], 3, 2)).toEqual({ shown: ['a', 'b'], hidden: 1 });
    // The count is the one the API states, also when the list at hand is shorter.
    const { transitive } = hub.impact;
    expect(transitive.entities.length).toBeLessThan(transitive.count);
    const cut = capped(transitive.entities, transitive.count);
    expect(cut.shown).toHaveLength(LIST_LIMIT);
    expect(cut.hidden).toBe(transitive.count - LIST_LIMIT);
    expect(moreNotShown(cut.hidden)).toBe(`${transitive.count - LIST_LIMIT} more not shown`);
    expect(moreNotShown(0)).toBe('');
  });

  it('writes a sample with its total, never as the whole list when it is not', () => {
    expect(sampleText({ total: 0, sample: [] })).toBe('0');
    expect(sampleText({ total: 2, sample: ['a', 'b'] })).toBe('2: a, b');
    expect(sampleText({ total: 12, sample: ['a', 'b'] })).toBe(
      '12: a, b and 10 more not shown',
    );
  });

  it('states the evidence of a blast radius label with the words that go with it', () => {
    expect(evidenceFacts(evidenceOf(db, 'potential-spof'))).toEqual([
      {
        name: 'Blast radius (upper bound over declared dependencies)',
        value: '5',
      },
      { name: 'Potential SPOF floor', value: '5' },
      {
        name: 'Declared systems of the transitive dependents',
        value:
          '4: system:default/orders, system:default/payments, system:default/shipping, system:default/storefront',
      },
      {
        name: 'Declared owners of the transitive dependents',
        value:
          '4: group:default/team-orders, group:default/team-payments, group:default/team-shipping, group:default/team-web',
      },
      { name: 'Multi-provider APIs inside the blast radius', value: '0' },
    ]);
  });

  it('states the evidence of every other kind of label from the numbers of the API', () => {
    expect(evidenceFacts(evidenceOf(db, 'shared-resource'))).toEqual([
      {
        name: 'Declared systems of the direct dependents',
        value: '3: system:default/orders, system:default/payments, system:default/shipping',
      },
      {
        name: 'Declared owners of the direct dependents',
        value:
          '3: group:default/team-orders, group:default/team-payments, group:default/team-shipping',
      },
      {
        name: 'Direct dependents',
        value:
          '4: component:default/o1, component:default/o2, component:default/p1, component:default/s1',
      },
    ]);
    // Connectivity, direction dropped: sizes of pieces, and no word of propagation.
    const separation = evidenceFacts(evidenceOf(l1, 'cluster-coupling'));
    expect(separation).toEqual([
      { name: 'Nodes outside the largest piece without it', value: '5' },
      { name: 'Sizes of the pieces', value: '5, 6' },
      { name: 'Separated floor', value: '5' },
      {
        name: 'Island of the declared graph, direction dropped',
        value: 'island:component:default/l1 (12 nodes)',
      },
    ]);
    expect(JSON.stringify(separation)).not.toMatch(/propagat|spread|fail/i);
    expect(evidenceFacts(evidenceOf(l1, 'transit-point'))).toEqual([
      { name: 'Betweenness', value: '0.1429' },
      { name: 'Before normalization', value: '30' },
      { name: 'Transit floor', value: '5' },
      { name: 'Rank', value: '1 of 16; the top 5 percent ends at rank 1' },
      { name: 'Direct fan-in', value: '2' },
      { name: 'Direct fan-out', value: '1' },
    ]);
    expect(evidenceFacts(evidenceOf(hub, 'fan-in-hub'))).toEqual([
      { name: 'direct fan-in', value: '396' },
      { name: 'Floor', value: '5' },
      { name: 'Rank', value: '1 of 9066; the top 5 percent ends at rank 454' },
      {
        name: 'Counted',
        value: expect.stringMatching(/^396: component:default\/job-00057, .* and 386 more not shown$/),
      },
    ]);
    expect(
      evidenceFacts({
        kind: 'cycle',
        group: 'cycle:component:default/x',
        size: 3,
        excludedTypeMembers: 1,
        throughMultiProviderApi: true,
      }),
    ).toEqual([
      { name: 'Cycle of declared dependencies', value: 'cycle:component:default/x' },
      { name: 'Members', value: '3' },
      { name: 'Members of an excluded type', value: '1' },
      { name: 'Through a multi-provider API', value: 'yes' },
    ]);
  });

  it('lists a breakdown in the order of the API, with what declares nothing last', () => {
    expect(breakdownRows(db.impact.bySystem, db.impact.undeclaredSystem)).toEqual([
      { name: 'system:default/orders', count: 2 },
      { name: 'system:default/payments', count: 1 },
      { name: 'system:default/shipping', count: 1 },
      { name: 'system:default/storefront', count: 1 },
    ]);
    expect(breakdownRows({ b: 1, a: 2 }, 3)).toEqual([
      { name: 'b', count: 1 },
      { name: 'a', count: 2 },
      { name: 'not declared', count: 3 },
    ]);
  });

  it('writes each confidence check as passed or failed, in words', () => {
    expect(confidenceChecks(l1.confidence)).toEqual([
      { name: 'Owner declared', passed: true, detail: 'group:default/team-bridge' },
      { name: 'System declared', passed: true, detail: 'system:default/left' },
      {
        name: 'API definitions parsed',
        passed: true,
        detail: '0 of 0 APIs not parsed',
      },
      {
        name: 'Neighbors that declare a dependency edge themselves',
        passed: true,
        detail: '3 of 3 direct neighbors; at least a share of 0.5 is needed',
      },
    ]);
    expect(
      confidenceChecks({
        ...l1.confidence,
        ownerDeclared: { passed: false, declared: null },
      })[0],
    ).toEqual({ name: 'Owner declared', passed: false, detail: 'not declared' });
  });

  it('says what was read of an API definition', () => {
    expect(
      definitionText({ format: 'openapi', status: 'parsed', reason: '', fullyParsed: true }),
    ).toBe('openapi definition, parsed');
    expect(
      definitionText({
        format: 'openapi',
        status: 'partial',
        reason: 'a $ref points outside the document',
        fullyParsed: false,
      }),
    ).toBe('openapi definition, partial: a $ref points outside the document');
  });

  it('writes an operation of each definition format as one line', () => {
    expect(operationText({ method: 'GET', path: '/orders/{id}' })).toBe('GET /orders/{id}');
    expect(operationText({ action: 'publish', channel: 'orders.created' })).toBe(
      'publish orders.created',
    );
    expect(operationText({ service: 'inventory.Stock', method: 'Reserve' })).toBe(
      'inventory.Stock.Reserve',
    );
    expect(operationText({ root: 'Query', field: 'product' })).toBe('Query product');
  });

  it('cuts a long text and says how much of it is left out', () => {
    expect(clamped('short', 10)).toBe('short');
    expect(clamped('abcdefghij-and-more', 10)).toBe(
      'abcdefghij… (9 more characters not shown)',
    );
  });
});

describe('sizesText', () => {
  it('writes a size that repeats once, with the number of pieces that have it', () => {
    expect(sizesText([5, 6])).toBe('5, 6');
    expect(sizesText([1, 1, 1, 1646])).toBe('1 (3 pieces), 1646');
    expect(sizesText([])).toBe('');
  });
});
