import coverage from '../../__testUtils__/recorded/shared-database/coverage.json';
import overview from '../../__testUtils__/recorded/shared-database/overview.json';
import targets from '../../__testUtils__/recorded/shared-database/targets.json';
import type { CoverageResponse, OverviewResponse, TargetsResponse } from '../../api';
import { activeFacets, facetOptions, facetQuery, NO_FACETS } from './facets';

const labels = (targets as TargetsResponse).data.labelCounts;

describe('the facets of the Targets view', () => {
  it('offer the kinds and the labels before the other values are read', () => {
    const options = facetOptions(labels);

    expect(options.kind.map(option => option.id)).toEqual([
      'component',
      'api',
      'resource',
    ]);
    expect(options.label.map(option => option.id)).toEqual(labels.map(l => l.id));
    expect(options.system).toEqual([]);
    expect(options.domain).toEqual([]);
    expect(options.owner).toEqual([]);
  });

  it('offer only declared systems, domains and owners, in the order of the API', () => {
    const options = facetOptions(
      labels,
      overview as OverviewResponse,
      coverage as unknown as CoverageResponse,
    );

    // The group of the targets with no declared owner has no ref: it is not a value.
    expect(coverage.data.breakdown.byOwner.some(group => group.ref === null)).toBe(true);
    expect(options.owner.map(option => option.id)).toEqual(
      coverage.data.breakdown.byOwner.flatMap(group => group.ref ?? []),
    );
    expect(options.system.map(option => option.id)).toEqual(
      overview.data.bySystem.groups.flatMap(group => group.ref ?? []),
    );
    expect(options.domain.map(option => option.id)).toEqual(['domain:default/retail']);
  });

  it('become the filters of a request, and their text', () => {
    const facets = {
      ...NO_FACETS,
      kind: ['resource'],
      label: ['cycle-member' as const],
    };

    expect(facetQuery(facets)).toEqual({
      kind: ['resource'],
      system: [],
      domain: [],
      owner: [],
      label: ['cycle-member'],
    });
    expect(activeFacets(facets, facetOptions(labels)).map(f => f.text)).toEqual([
      'Kind: Resource',
      'Label: Cycle member',
    ]);
    expect(activeFacets(NO_FACETS, facetOptions(labels))).toEqual([]);
  });
});
