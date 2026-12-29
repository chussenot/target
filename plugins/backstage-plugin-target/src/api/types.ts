// Names for the documents of the TARGET API. Every shape comes from ./generated/openapi.ts,
// which `yarn types` writes from openapi/target.openapi.json: nothing here describes a field.
import type { components, operations } from './generated/openapi';

type Schemas = components['schemas'];
type QueryOf<Operation extends keyof operations> = NonNullable<
  operations[Operation]['parameters']['query']
>;

export type Problem = Schemas['Problem'];
export type SnapshotInfo = Schemas['SnapshotInfo'];
export type AnalysisInfo = Schemas['AnalysisInfo'];

export type TargetsResponse = Schemas['Envelope_TargetsPage'];
export type TargetsRequest = QueryOf<'listTargets'>;
export type TargetsSort = NonNullable<TargetsRequest['sort']>;
export type Target = Schemas['Target'];
export type Dimension = Schemas['Dimension'];
export type Label = Schemas['Label'];
export type LabelId = Schemas['LabelId'];
export type LabelCount = Schemas['LabelCount'];
export type TargetsFacets = Schemas['TargetsFacets'];
export type TargetsFacetValue = Schemas['TargetsFacetValue'];

export type CoverageResponse = Schemas['Envelope_Coverage'];
export type CoverageRequest = QueryOf<'getCoverage'>;

export type OverviewResponse = Schemas['Envelope_Overview'];
export type OverviewRequest = QueryOf<'getOverview'>;

export type NeighborhoodResponse = Schemas['Envelope_Neighborhood'];
export type NeighborhoodRequest = QueryOf<'getNeighborhood'>;
export type GraphNode = Schemas['GraphNode'];
export type GraphEdge = Schemas['GraphEdge'];

/** What every JSON answer of the API carries beside its data. */
export type Provenance = {
  snapshot: SnapshotInfo;
  analysis: AnalysisInfo;
};
