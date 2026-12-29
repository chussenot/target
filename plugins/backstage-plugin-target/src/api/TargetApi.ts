import { createApiRef } from '@backstage/frontend-plugin-api';
import type {
  CoverageRequest,
  CoverageResponse,
  NeighborhoodRequest,
  NeighborhoodResponse,
  OverviewRequest,
  OverviewResponse,
  TargetsRequest,
  TargetsResponse,
} from './types';

/**
 * The TARGET HTTP API as the views use it: read-only, one method per endpoint. A failure is
 * a `TargetApiError`.
 */
export interface TargetApi {
  /** `GET /api/v1/targets`: one page of the ranked targets. */
  listTargets(request?: TargetsRequest): Promise<TargetsResponse>;
  /** `GET /api/v1/coverage`: what the catalog declares and what it leaves out. */
  getCoverage(request?: CoverageRequest): Promise<CoverageResponse>;
  /** `GET /api/v1/graph/overview`: the declared dependency edges by system and by domain. */
  getOverview(request?: OverviewRequest): Promise<OverviewResponse>;
  /** `GET /api/v1/graph/neighborhood`: the bounded neighbourhood of one entity. */
  getNeighborhood(request: NeighborhoodRequest): Promise<NeighborhoodResponse>;
}

export const targetApiRef = createApiRef<TargetApi>().with({
  id: 'plugin.target.api',
  pluginId: 'target',
});
