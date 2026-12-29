import type { Problem } from './types';

/**
 * What a failed request means for a view:
 *
 * - `unauthorized`: the proxy or the service refused the credentials (401, 403).
 * - `stale`: the snapshot or the cursor the request named is no longer held (410, or 404 for
 *   the snapshot). The view starts again on the current snapshot.
 * - `not-found`: the service knows no such entity or route (any other 404).
 * - `invalid`: the service refused a parameter (400).
 * - `unavailable`: the service could not be reached, is not ready, or failed (everything else).
 */
export type TargetApiErrorKind =
  | 'unauthorized'
  | 'stale'
  | 'not-found'
  | 'invalid'
  | 'unavailable';

const PROBLEM_JSON = 'application/problem+json';
const SNAPSHOT_NOT_HELD = 'urn:target:problem:snapshot-not-held';

/** A refusal or a failure of the TARGET API, with nothing in it but what may be shown. */
export class TargetApiError extends Error {
  readonly kind: TargetApiErrorKind;
  /** The HTTP status, absent when no answer came. */
  readonly status?: number;
  /** The `type` of the problem document, when the service sent one. */
  readonly problemType?: string;
  /** The title of the problem document. */
  readonly title?: string;
  /** The detail of the problem document. */
  readonly detail?: string;

  constructor(options: {
    kind: TargetApiErrorKind;
    status?: number;
    problem?: Pick<Problem, 'type' | 'title' | 'detail'>;
  }) {
    super(
      options.problem?.title ??
        (options.status === undefined
          ? 'TARGET could not be reached'
          : `TARGET answered ${options.status}`),
    );
    this.name = 'TargetApiError';
    this.kind = options.kind;
    this.status = options.status;
    this.problemType = options.problem?.type;
    this.title = options.problem?.title;
    this.detail = options.problem?.detail ?? undefined;
  }

  /** The error for a request that got no answer at all. */
  static unreachable(): TargetApiError {
    return new TargetApiError({ kind: 'unavailable' });
  }

  /**
   * The error for an answer that is not a success. Only an RFC 9457 problem document is read,
   * and only its `type`, `title` and `detail`: any other body, such as the error page of a
   * proxy with its stack trace, is dropped unread.
   */
  static async fromResponse(response: Response): Promise<TargetApiError> {
    const problem = await readProblem(response);
    return new TargetApiError({
      kind: kindOf(response.status, problem?.type),
      status: response.status,
      problem,
    });
  }
}

function kindOf(status: number, problemType?: string): TargetApiErrorKind {
  if (status === 401 || status === 403) {
    return 'unauthorized';
  }
  if (status === 410 || (status === 404 && problemType === SNAPSHOT_NOT_HELD)) {
    return 'stale';
  }
  if (status === 404) {
    return 'not-found';
  }
  if (status === 400) {
    return 'invalid';
  }
  return 'unavailable';
}

async function readProblem(
  response: Response,
): Promise<Pick<Problem, 'type' | 'title' | 'detail'> | undefined> {
  const mediaType = response.headers.get('content-type') ?? '';
  if (!mediaType.toLowerCase().startsWith(PROBLEM_JSON)) {
    return undefined;
  }
  let body: unknown;
  try {
    body = await response.json();
  } catch {
    return undefined;
  }
  if (typeof body !== 'object' || body === null) {
    return undefined;
  }
  const { type, title, detail } = body as Record<string, unknown>;
  if (typeof type !== 'string' || typeof title !== 'string') {
    return undefined;
  }
  return { type, title, detail: typeof detail === 'string' ? detail : null };
}
