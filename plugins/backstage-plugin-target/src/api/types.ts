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
export type Neighborhood = Schemas['Neighborhood'];
export type GraphNode = Schemas['GraphNode'];
export type GraphEdge = Schemas['GraphEdge'];
/** Which way a neighbourhood is expanded from its centre. */
export type Direction = Schemas['Direction'];
/** A class of dependency edges a neighbourhood can be asked for. */
export type DependencyClass = NonNullable<
  NeighborhoodRequest['classes']
>[number];

export type PathResponse = Schemas['Envelope_PathResult'];
export type PathRequest = QueryOf<'getPath'>;
export type PathResult = Schemas['PathResult'];

/** The dossier of one target. Its sections stand beside `snapshot` and `analysis`. */
export type Dossier = Schemas['Dossier'];
/** The dossier is asked for as JSON or as Markdown by two methods: `format` is theirs. */
export type DossierRequest = Omit<QueryOf<'getDossier'>, 'format'>;
export type DossierEntity = Schemas['Entity'];
export type DossierWhy = Schemas['Why'];
export type DossierConfidence = Schemas['Confidence'];
export type Evidence = Label['evidence'];
export type Sample = Schemas['Sample'];

export type WhatIfResponse = Schemas['Envelope_WhatIf'];
export type WhatIfRequest = QueryOf<'getWhatIf'>;
export type WhatIf = Schemas['WhatIf'];

/** What every JSON answer of the API carries beside its data. */
export type Provenance = {
  snapshot: SnapshotInfo;
  analysis: AnalysisInfo;
};
