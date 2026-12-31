import type { DiscoveryApi, FetchApi } from '@backstage/frontend-plugin-api';
import type { TargetApi } from './TargetApi';
import { TargetApiError } from './TargetApiError';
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

/** The proxy endpoint of `proxy.endpoints` in the Backstage configuration. */
const PROXY_ENDPOINT = '/target';

type QueryValue = string | number | boolean | readonly string[] | undefined;

/**
 * The TARGET API through the Backstage proxy. The base URL comes from the discovery API at
 * every call, the request goes through the fetch API, which adds the user's Backstage
 * credentials, and the method is always GET. The TARGET token is added by the proxy, on the
 * server: this class never sees it.
 */
export class TargetClient implements TargetApi {
  readonly #discoveryApi: DiscoveryApi;
  readonly #fetchApi: FetchApi;

  constructor(options: { discoveryApi: DiscoveryApi; fetchApi: FetchApi }) {
    this.#discoveryApi = options.discoveryApi;
    this.#fetchApi = options.fetchApi;
  }

  listTargets(request: TargetsRequest = {}): Promise<TargetsResponse> {
    return this.#get('/api/v1/targets', request);
  }

  getDossier(request: DossierRequest): Promise<Dossier> {
    return this.#get('/api/v1/dossier', request);
  }

  getDossierMarkdown(request: DossierRequest): Promise<string> {
    return this.#getText('/api/v1/dossier', { ...request, format: 'md' });
  }

  getWhatIf(request: WhatIfRequest): Promise<WhatIfResponse> {
    return this.#get('/api/v1/whatif', request);
  }

  getProposal(request: ProposalRequest): Promise<ProposalResponse> {
    return this.#get('/api/v1/proposal', request);
  }

  getProposalYaml(request: ProposalRequest): Promise<string> {
    return this.#getText('/api/v1/proposal', { ...request, format: 'yaml' });
  }

  listProposals(request: StoredProposalsRequest = {}): Promise<StoredProposalsResponse> {
    return this.#get('/api/v1/proposals', request);
  }

  getStoredProposalYaml(request: StoredProposalRequest): Promise<string> {
    return this.#getText('/api/v1/proposal', { ...request, format: 'yaml' });
  }

  getPackage(request: PackageRequest): Promise<PackageResponse> {
    return this.#get('/api/v1/proposal/package', request);
  }

  listResults(request: ResultsRequest): Promise<ResultsResponse> {
    return this.#get('/api/v1/results', request);
  }

  getCoverage(request: CoverageRequest = {}): Promise<CoverageResponse> {
    return this.#get('/api/v1/coverage', request);
  }

  getOverview(request: OverviewRequest = {}): Promise<OverviewResponse> {
    return this.#get('/api/v1/graph/overview', request);
  }

  getNeighborhood(request: NeighborhoodRequest): Promise<NeighborhoodResponse> {
    return this.#get('/api/v1/graph/neighborhood', request);
  }

  getPath(request: PathRequest): Promise<PathResponse> {
    return this.#get('/api/v1/graph/path', request);
  }

  async #get<T>(path: string, query: Record<string, QueryValue>): Promise<T> {
    const response = await this.#send(path, query);
    try {
      return (await response.json()) as T;
    } catch {
      throw new TargetApiError({ kind: 'unavailable', status: response.status });
    }
  }

  /** The body of an answer that is not JSON, as it was sent. */
  async #getText(path: string, query: Record<string, QueryValue>): Promise<string> {
    const response = await this.#send(path, query);
    try {
      return await response.text();
    } catch {
      throw new TargetApiError({ kind: 'unavailable', status: response.status });
    }
  }

  /** One GET through the proxy. An answer that is not a success is thrown as its error. */
  async #send(
    path: string,
    query: Record<string, QueryValue>,
  ): Promise<Response> {
    let response: Response;
    try {
      const proxyUrl = await this.#discoveryApi.getBaseUrl('proxy');
      response = await this.#fetchApi.fetch(
        `${proxyUrl}${PROXY_ENDPOINT}${path}${queryString(query)}`,
        { method: 'GET' },
      );
    } catch {
      throw TargetApiError.unreachable();
    }
    if (!response.ok) {
      throw await TargetApiError.fromResponse(response);
    }
    return response;
  }
}

/** Repeats a list parameter once per value, and leaves out what is absent or empty. */
function queryString(query: Record<string, QueryValue>): string {
  const params = new URLSearchParams();
  for (const [name, value] of Object.entries(query)) {
    if (value === undefined) {
      continue;
    }
    if (typeof value === 'object') {
      for (const item of value) {
        params.append(name, item);
      }
    } else {
      params.append(name, String(value));
    }
  }
  const text = params.toString();
  return text ? `?${text}` : '';
}
