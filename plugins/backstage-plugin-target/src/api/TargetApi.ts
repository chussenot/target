import { createApiRef } from '@backstage/frontend-plugin-api';
import type {
  CoverageRequest,
  CoverageResponse,
  Dossier,
  DossierRequest,
  NeighborhoodRequest,
  NeighborhoodResponse,
  OverviewRequest,
  OverviewResponse,
  PathRequest,
  PathResponse,
  TargetsRequest,
  TargetsResponse,
  WhatIfRequest,
  WhatIfResponse,
} from './types';

/**
 * The TARGET HTTP API as the views use it: read-only, one method per endpoint. A failure is
 * a `TargetApiError`.
 */
export interface TargetApi {
  /** `GET /api/v1/targets`: one page of the ranked targets. */
  listTargets(request?: TargetsRequest): Promise<TargetsResponse>;
  /** `GET /api/v1/dossier`: the dossier of one target, as the JSON document. */
  getDossier(request: DossierRequest): Promise<Dossier>;
  /**
   * `GET /api/v1/dossier?format=md`: the same dossier as Markdown. The answer is text of the
   * API: show it as text, never as markup.
   */
  getDossierMarkdown(request: DossierRequest): Promise<string>;
  /**
   * `GET /api/v1/whatif`: what the declared dependency graph loses without some nodes and
   * edges. A computation: the service stores nothing and changes nothing.
   */
  getWhatIf(request: WhatIfRequest): Promise<WhatIfResponse>;
  /** `GET /api/v1/coverage`: what the catalog declares and what it leaves out. */
  getCoverage(request?: CoverageRequest): Promise<CoverageResponse>;
  /** `GET /api/v1/graph/overview`: the declared dependency edges by system and by domain. */
  getOverview(request?: OverviewRequest): Promise<OverviewResponse>;
  /** `GET /api/v1/graph/neighborhood`: the bounded neighbourhood of one entity. */
  getNeighborhood(request: NeighborhoodRequest): Promise<NeighborhoodResponse>;
  /**
   * `GET /api/v1/graph/path`: the shortest declared dependency path along which `from`
   * requires `to`. An answer without a path is a success with `found: false`.
   */
  getPath(request: PathRequest): Promise<PathResponse>;
}

export const targetApiRef = createApiRef<TargetApi>().with({
  id: 'plugin.target.api',
  pluginId: 'target',
});
