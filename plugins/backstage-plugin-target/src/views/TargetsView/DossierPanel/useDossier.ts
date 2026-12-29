import { useCallback, useEffect, useState } from 'react';
import type { Dossier, TargetApi, TargetApiError } from '../../../api';
import {
  asTargetApiError,
  useRequest,
  type RequestState,
} from '../../../hooks/useRequest';

/** The Markdown form of a dossier: not asked for, on its way, read, or failed. */
export type MarkdownState =
  | { status: 'hidden' }
  | { status: 'loading' }
  | { status: 'ready'; text: string }
  | { status: 'failed'; error: TargetApiError };

/**
 * The dossier of one target on the snapshot of the view. Both requests, the JSON document
 * and the Markdown form the user may ask for, name that snapshot: a dossier never comes
 * from another snapshot than the table beside it.
 */
export function useDossier(
  api: TargetApi,
  entityRef: string,
  snapshot: string,
): {
  dossier: RequestState<Dossier> & { retry: () => void };
  markdown: MarkdownState;
  showMarkdown: () => void;
  hideMarkdown: () => void;
} {
  const request = useCallback(
    () => api.getDossier({ ref: entityRef, snapshot }),
    [api, entityRef, snapshot],
  );
  const dossier = useRequest(request);

  const [wanted, setWanted] = useState(0);
  const [markdown, setMarkdown] = useState<MarkdownState>({ status: 'hidden' });
  useEffect(() => {
    if (wanted === 0) {
      setMarkdown({ status: 'hidden' });
      return undefined;
    }
    let current = true;
    setMarkdown({ status: 'loading' });
    api.getDossierMarkdown({ ref: entityRef, snapshot }).then(
      text => {
        if (current) {
          setMarkdown({ status: 'ready', text });
        }
      },
      error => {
        if (current) {
          setMarkdown({ status: 'failed', error: asTargetApiError(error) });
        }
      },
    );
    return () => {
      current = false;
    };
  }, [api, entityRef, snapshot, wanted]);

  const showMarkdown = useCallback(() => setWanted(n => n + 1), []);
  const hideMarkdown = useCallback(() => setWanted(0), []);
  return { dossier, markdown, showMarkdown, hideMarkdown };
}
