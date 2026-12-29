import type { DiscoveryApi, FetchApi } from '@backstage/frontend-plugin-api';
import type { TargetApi } from './TargetApi';
import { TargetApiError } from './TargetApiError';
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

  getCoverage(request: CoverageRequest = {}): Promise<CoverageResponse> {
    return this.#get('/api/v1/coverage', request);
  }

  getOverview(request: OverviewRequest = {}): Promise<OverviewResponse> {
    return this.#get('/api/v1/graph/overview', request);
  }

  getNeighborhood(request: NeighborhoodRequest): Promise<NeighborhoodResponse> {
    return this.#get('/api/v1/graph/neighborhood', request);
  }

  async #get<T>(path: string, query: Record<string, QueryValue>): Promise<T> {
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
    try {
      return (await response.json()) as T;
    } catch {
      throw new TargetApiError({ kind: 'unavailable', status: response.status });
    }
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
