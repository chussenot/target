import type { TargetConfig } from '../config';
import {
  errorOfProblem,
  noAnswerInTime,
  unreachable,
  unusableAnswer,
} from './errors';
import type { AnswerOf, QueryOf, Route } from './types';

/**
 * How long a call waits for a whole answer. The service gives up a request after 30 seconds and
 * says so: five more let that refusal arrive, and stay under the 60 seconds an MCP client waits
 * by default.
 */
export const TIMEOUT_MS = 35_000;

/**
 * The most bytes read of an answer, once decompressed. The largest answer measured at 10,000
 * entities is a dossier of 2.5 MB (docs/explanation/studies/performance-baseline.md): three
 * times that passes, and an address that streams without end does not fill the memory of the backend.
 */
export const MAX_ANSWER_BYTES = 8 * 1024 * 1024;

/**
 * Reads one route of the TARGET service: one GET, and the document it answers with. Every
 * failure is an error of ./errors, fit to be given to the caller of an action as it is.
 */
export type TargetClient = <R extends Route>(
  route: R,
  query: QueryOf<R>,
) => Promise<AnswerOf<R>>;

/**
 * The client of the service of this configuration. It sends one request a call: no retry, no
 * cache, and no redirect followed, which could take the token to another address.
 */
export function createTargetClient(
  config: TargetConfig,
  options: { timeoutMs?: number } = {},
): TargetClient {
  const { timeoutMs = TIMEOUT_MS } = options;

  return async <R extends Route>(route: R, query: QueryOf<R>) => {
    const signal = AbortSignal.timeout(timeoutMs);
    let response: Response;
    let body: string | undefined;
    try {
      response = await fetch(`${config.baseUrl}${route}${search(query)}`, {
        method: 'GET',
        headers: {
          Accept: 'application/json',
          Authorization: `Bearer ${config.token}`,
        },
        redirect: 'manual',
        signal,
      });
      body = await readBounded(response);
    } catch (error) {
      // The error of `fetch` names the address: only its code goes further.
      throw signal.aborted ? noAnswerInTime() : unreachable(error);
    }
    if (body === undefined) {
      throw unusableAnswer('answer-too-large');
    }
    if (!response.ok) {
      throw refusal(response, body);
    }
    const document = isMedia(response, 'application/json')
      ? parse(body)
      : undefined;
    if (document === undefined) {
      throw unusableAnswer('not-json');
    }
    if (!isAnswer(document)) {
      throw unusableAnswer('unexpected-shape');
    }
    return document as AnswerOf<R>;
  };
}

function refusal(response: Response, body: string): Error {
  const problem = isMedia(response, 'application/problem+json')
    ? errorOfProblem(parse(body), response.headers.get('retry-after'))
    : undefined;
  return problem ?? unusableAnswer(`status-${response.status}`);
}

/** The body as text, or nothing once it passes the bound: the rest is not read. */
async function readBounded(response: Response): Promise<string | undefined> {
  const chunks: Uint8Array[] = [];
  let size = 0;
  if (response.body) {
    for await (const chunk of response.body) {
      size += chunk.byteLength;
      if (size > MAX_ANSWER_BYTES) {
        return undefined;
      }
      chunks.push(chunk);
    }
  }
  return Buffer.concat(chunks).toString('utf8');
}

function isMedia(response: Response, mediaType: string): boolean {
  const [given] = (response.headers.get('content-type') ?? '').split(';');
  return given.trim().toLowerCase() === mediaType;
}

function parse(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

/** Every document of the service names its snapshot or, when it depends on none, its tool version. */
function isAnswer(document: unknown): boolean {
  const { snapshot, toolVersion } = Object(document) as {
    snapshot?: unknown;
    toolVersion?: unknown;
  };
  const { id } = Object(snapshot) as { id?: unknown };
  return typeof id === 'string' || typeof toolVersion === 'string';
}

/** Repeats a list parameter once per value, and leaves out what is absent. */
function search(query: object): string {
  const params = new URLSearchParams();
  for (const [name, value] of Object.entries(query)) {
    for (const item of Array.isArray(value) ? value : [value]) {
      if (item !== undefined) {
        params.append(name, String(item));
      }
    }
  }
  const text = params.toString();
  return text ? `?${text}` : '';
}
