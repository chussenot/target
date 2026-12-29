import { useCallback, useRef, useState } from 'react';
import type { TargetApi, TargetApiError, WhatIfResponse } from '../../../api';
import { asTargetApiError } from '../../../hooks/useRequest';
import {
  addRemoval,
  dropRemoval,
  removalsOf,
  whatIfQuery,
  type RemovalKind,
  type Removals,
} from './removals';

/** The result of a what-if: not asked for, on its way, computed, or failed. */
export type WhatIfState =
  | { status: 'idle' }
  | { status: 'loading' }
  | { status: 'ready'; value: WhatIfResponse; removals: Removals }
  | { status: 'failed'; error: TargetApiError };

/**
 * The what-if of the selected target: what it removes, and the result the API computed for
 * that on the snapshot of the view. A removal is refused here, in words, when the API would
 * refuse the request for its number: nothing is sent then. Changing the removals drops the
 * result, which was computed for other ones.
 */
export function useWhatIf(api: TargetApi, target: string, snapshot: string) {
  const [removals, setRemovals] = useState<Removals>(() => removalsOf(target));
  const [refusal, setRefusal] = useState<string>();
  const [result, setResult] = useState<WhatIfState>({ status: 'idle' });
  /** Counts the requests: the answer of an earlier one is dropped. */
  const request = useRef(0);

  const add = useCallback(
    (kind: RemovalKind, value: string): boolean => {
      const outcome = addRemoval(removals, kind, value);
      if ('refused' in outcome) {
        setRefusal(outcome.refused);
        return false;
      }
      request.current++;
      setRefusal(undefined);
      setRemovals(outcome.removals);
      setResult({ status: 'idle' });
      return true;
    },
    [removals],
  );

  const drop = useCallback((kind: RemovalKind, value: string) => {
    request.current++;
    setRefusal(undefined);
    setRemovals(current => dropRemoval(current, kind, value));
    setResult({ status: 'idle' });
  }, []);

  const run = useCallback(() => {
    const mine = ++request.current;
    setRefusal(undefined);
    setResult({ status: 'loading' });
    api.getWhatIf(whatIfQuery(removals, snapshot)).then(
      value => {
        if (mine === request.current) {
          setResult({ status: 'ready', value, removals });
        }
      },
      error => {
        if (mine === request.current) {
          setResult({ status: 'failed', error: asTargetApiError(error) });
        }
      },
    );
  }, [api, removals, snapshot]);

  return { removals, refusal, result, add, drop, run };
}
