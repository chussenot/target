// What the component tests share: the real client against a mock service worker that
// replays recorded answers of `target serve` (scripts/record_plugin_responses.sh).
import { mockApis } from '@backstage/frontend-test-utils';
import { http, HttpResponse, type JsonBodyType } from 'msw';
import { targetApiRef, TargetClient } from '../api';
import type { Problem } from '../api';

/** The proxy base URL the mock discovery API answers: not the default of any application. */
export const PROXY_URL = 'http://backstage.test:7007/api/proxy';
/** The TARGET API behind the proxy endpoint. */
export const API_URL = `${PROXY_URL}/target/api/v1`;

/** The real client, with the discovery API of the tests and the fetch the worker intercepts. */
export function testClient(discoveryUrl = 'http://backstage.test:7007') {
  return new TargetClient({
    discoveryApi: mockApis.discovery({ baseUrl: discoveryUrl }),
    fetchApi: { fetch: (input, init) => fetch(input, init) },
  });
}

/** The `apis` entry of `renderInTestApp` that gives a view the real client. */
export function testApi() {
  return [targetApiRef, testClient()] as const;
}

/** A request the worker saw: its method and its parsed address. */
export type Seen = { method: string; url: URL };

/**
 * A handler that answers GET on one path of the API with `answer`, which may read the
 * request, and that notes every request in `seen`.
 */
export function replay(
  path: string,
  answer: JsonBodyType | ((url: URL) => Response | JsonBodyType),
  seen: Seen[] = [],
) {
  return http.get(`${API_URL}${path}`, ({ request }) => {
    const url = new URL(request.url);
    seen.push({ method: request.method, url });
    const body = typeof answer === 'function' ? answer(url) : answer;
    return body instanceof Response ? body : HttpResponse.json(body);
  });
}

/** A recorded problem document as the service sends it: its status and its media type. */
export function problem(document: unknown): Response {
  const body = document as Problem;
  return new Response(JSON.stringify(body), {
    status: body.status,
    headers: { 'content-type': 'application/problem+json' },
  });
}
