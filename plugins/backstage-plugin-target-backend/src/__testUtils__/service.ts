import {
  createServer,
  type IncomingHttpHeaders,
  type RequestListener,
} from 'node:http';
import type { AddressInfo } from 'node:net';

/** One request the service received. */
export interface Seen {
  method?: string;
  url: URL;
  headers: IncomingHttpHeaders;
}

/** A stand-in for `target serve`: a real HTTP server on a loopback port. */
export interface Service {
  readonly baseUrl: string;
  /** Every request received, in order. */
  readonly seen: Seen[];
  /** What answers from now on. */
  answer(listener: RequestListener): void;
  close(): Promise<void>;
}

export async function startService(): Promise<Service> {
  let listener: RequestListener = (_request, response) => response.end();
  const seen: Seen[] = [];
  const server = createServer((request, response) => {
    seen.push({
      method: request.method,
      url: new URL(request.url ?? '', 'http://service'),
      headers: request.headers,
    });
    listener(request, response);
  });
  await new Promise<void>(resolve => {
    server.listen(0, '127.0.0.1', resolve);
  });
  return {
    baseUrl: `http://127.0.0.1:${(server.address() as AddressInfo).port}`,
    seen,
    answer(next) {
      listener = next;
    },
    close() {
      const closed = new Promise<void>(resolve => {
        server.close(() => resolve());
      });
      server.closeAllConnections();
      return closed;
    },
  };
}

/**
 * Lets this test file reach the loopback service. The test configuration of Backstage replaces
 * `fetch` by one that refuses, and opens it to whoever wraps it, as a mock service worker does.
 */
export function allowRealFetch(): void {
  const guarded = global.fetch;
  global.fetch = (input, init) => guarded(input, init);
}

/** Answers with a JSON document. */
export function json(document: unknown, status = 200): RequestListener {
  return (_request, response) => {
    response.writeHead(status, { 'content-type': 'application/json' });
    response.end(JSON.stringify(document));
  };
}

/** Answers with a problem document, as `crates/target-cli/src/serve/problem.rs` writes it. */
export function problem(
  code: string,
  status: number,
  members: { detail?: string; parameter?: string } = {},
  headers: Record<string, string> = {},
): RequestListener {
  return (_request, response) => {
    response.writeHead(status, {
      'content-type': 'application/problem+json',
      ...headers,
    });
    response.end(
      JSON.stringify({
        type: `urn:target:problem:${code}`,
        title: 'A title of the service',
        status,
        ...members,
      }),
    );
  };
}
