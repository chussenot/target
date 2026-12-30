import { useCallback, useEffect, useState } from 'react';
import { TargetApiError } from '../api';

/** A request of a view: on its way, answered, or failed. */
export type RequestState<T> =
  | { status: 'loading' }
  | { status: 'ready'; value: T }
  | { status: 'failed'; error: TargetApiError };

/**
 * Runs `request` when the component mounts, when `request` changes and at each `retry`. The
 * answer of a request that was replaced is dropped. Pass a `request` that `useCallback` holds.
 */
export function useRequest<T>(
  request: () => Promise<T>,
): RequestState<T> & { retry: () => void } {
  const [attempt, setAttempt] = useState(0);
  const [state, setState] = useState<RequestState<T>>({ status: 'loading' });

  useEffect(() => {
    let current = true;
    setState({ status: 'loading' });
    request().then(
      value => {
        if (current) {
          setState({ status: 'ready', value });
        }
      },
      error => {
        if (current) {
          setState({ status: 'failed', error: asTargetApiError(error) });
        }
      },
    );
    return () => {
      current = false;
    };
  }, [request, attempt]);

  const retry = useCallback(() => setAttempt(n => n + 1), []);
  return { ...state, retry };
}

/** Anything thrown that is not an answer of the API counts as the API being unavailable. */
export function asTargetApiError(error: unknown): TargetApiError {
  return error instanceof TargetApiError ? error : TargetApiError.unreachable();
}
