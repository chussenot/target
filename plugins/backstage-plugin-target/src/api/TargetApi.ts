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
  PackageRequest,
  PackageResponse,
  PathRequest,
  PathResponse,
  ProposalRequest,
  ProposalResponse,
  ResultsRequest,
  ResultsResponse,
  StoredProposalRequest,
  StoredProposalsRequest,
  StoredProposalsResponse,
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
  /**
   * `GET /api/v1/proposal`: the draft of an experiment proposal for one target, or the refusal,
   * which is an answer and not an error. The service stores neither.
   */
  getProposal(request: ProposalRequest): Promise<ProposalResponse>;
  /**
   * `GET /api/v1/proposal?format=yaml`: the proposal of the same draft alone, as YAML. Ask for
   * it when `getProposal` gave a draft. The answer is text of the API: show it as text.
   */
  getProposalYaml(request: ProposalRequest): Promise<string>;
  /**
   * `GET /api/v1/proposals`: the stored proposals, each with its three facts, and the files that
   * give none. A service without a proposals directory says so in `data.noDirectory`.
   */
  listProposals(request?: StoredProposalsRequest): Promise<StoredProposalsResponse>;
  /** `GET /api/v1/proposal?id=…&format=yaml`: one stored proposal alone, as YAML. Text, as above. */
  getStoredProposalYaml(request: StoredProposalRequest): Promise<string>;
  /**
   * `GET /api/v1/proposal/package`: the Litmus files of a complete stored proposal, whole, or the
   * refusal, which is an answer and not an error. Nothing is applied and nothing is started.
   */
  getPackage(request: PackageRequest): Promise<PackageResponse>;
  /** `GET /api/v1/results`: the results that name one proposal. They change no label. */
  listResults(request: ResultsRequest): Promise<ResultsResponse>;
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
