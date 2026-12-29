import large from '../../__testUtils__/recorded/generated-large/targets-page-1.json';
import targets from '../../__testUtils__/recorded/shared-database/targets.json';
import type { TargetsResponse } from '../../api';
import {
  activeFacets,
  FACET_COUNTS_NOTE,
  facetOptions,
  facetQuery,
  NO_FACETS,
} from './facets';

const { facets, labelCounts } = (targets as TargetsResponse).data;
const options = facetOptions(facets, labelCounts);

describe('the facets of the Targets view', () => {
  it('offer the values of the targets answer, in its order, each with its count', () => {
    expect(options.kind).toEqual([
      { id: 'api', text: 'API', label: 'API (1)' },
      { id: 'component', text: 'Component', label: 'Component (8)' },
      { id: 'resource', text: 'Resource', label: 'Resource (1)' },
    ]);
    for (const name of ['system', 'domain', 'owner'] as const) {
      expect(options[name]).toEqual(
        facets[name].map(({ value, count }) => ({
          id: value,
          text: value,
          label: `${value} (${count})`,
        })),
      );
      expect(options[name].length).toBeGreaterThan(0);
    }
    expect(options.domain.map(option => option.id)).toEqual(['domain:default/retail']);
    // A label is named by the display text of the API, never by a text made here.
    expect(options.label).toEqual([
      { id: 'potential-spof', text: 'Potential SPOF', label: 'Potential SPOF (1)' },
      { id: 'shared-resource', text: 'Shared resource', label: 'Shared resource (1)' },
    ]);
  });

  it('say what the counts are over', () => {
    expect(FACET_COUNTS_NOTE).toMatch(/whole snapshot.*whatever the other facets/);
  });

  it('read every value of a large snapshot from one page of five rows', () => {
    const page = (large as TargetsResponse).data;
    const all = facetOptions(page.facets, page.labelCounts);

    expect(page.targets).toHaveLength(5);
    expect(all.system).toHaveLength(303);
    expect(all.domain).toHaveLength(20);
    expect(all.owner).toHaveLength(62);
    // The counts of the kinds add up to the targets of the snapshot.
    expect(page.facets.kind.reduce((sum, kind) => sum + kind.count, 0)).toBe(page.total);
  });

  it('become the filters of a request, and their text', () => {
    const chosen = {
      ...NO_FACETS,
      kind: ['resource'],
      label: ['potential-spof' as const],
    };

    expect(facetQuery(chosen)).toEqual({
      kind: ['resource'],
      system: [],
      domain: [],
      owner: [],
      label: ['potential-spof'],
    });
    // The text of an active facet has no count: the count is not the one of the filtered list.
    expect(activeFacets(chosen, options).map(f => f.text)).toEqual([
      'Kind: Resource',
      'Label: Potential SPOF',
    ]);
    expect(activeFacets(NO_FACETS, options)).toEqual([]);
  });
});
