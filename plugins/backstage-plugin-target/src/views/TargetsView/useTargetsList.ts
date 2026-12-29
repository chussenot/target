import { useCallback, useEffect, useRef, useState } from 'react';
import type {
  CoverageResponse,
  OverviewResponse,
  Target,
  TargetApi,
  TargetApiError,
  TargetsResponse,
  TargetsSort,
} from '../../api';
import { asTargetApiError } from '../../hooks/useRequest';
import { facetQuery, NO_FACETS, type Facets } from './facets';

/** The order the API gives when none is asked for. */
export const DEFAULT_SORT: TargetsSort = '-blast-radius';

type List = {
  /** The first page of the current order and facets: the snapshot, the counts, the labels. */
  first?: TargetsResponse;
  /** The rows loaded so far, in the order the API returned them. */
  rows: Target[];
  /** The cursor of the next page, absent after the last one. */
  nextCursor?: string;
  /** A first page is on its way: the rows shown, if any, are those of the request before. */
  loading: boolean;
  loadingMore: boolean;
  error?: TargetApiError;
};

type FacetSources = { overview: OverviewResponse; coverage: CoverageResponse };

/**
 * The list of the Targets view. Order and filters are the API's: a change of either asks for
 * a new first page, and more rows are asked for with the cursor of the page before.
 *
 * The snapshot id of the first answer is sent with every later request, so everything shown
 * comes from one snapshot. When the service no longer holds it, the error is `stale`, the
 * rows are dropped, and `reload` starts again on the snapshot the service serves.
 */
export function useTargetsList(api: TargetApi, pageSize: number) {
  const [sort, setSort] = useState<TargetsSort>(DEFAULT_SORT);
  const [facets, setFacets] = useState<Facets>(NO_FACETS);
  const [attempt, setAttempt] = useState(0);
  const [list, setList] = useState<List>({
    rows: [],
    loading: true,
    loadingMore: false,
  });
  const [sources, setSources] = useState<FacetSources>();
  const [sourcesError, setSourcesError] = useState<TargetApiError>();
  /** The snapshot the view is pinned to, from its first answer until a reload. */
  const pinned = useRef<string>();
  /** Counts the first-page requests: an answer for an earlier one is dropped. */
  const request = useRef(0);

  useEffect(() => {
    const mine = ++request.current;
    setList(previous => ({
      ...previous,
      loading: true,
      loadingMore: false,
      error: undefined,
    }));
    api
      .listTargets({
        sort,
        ...facetQuery(facets),
        limit: pageSize,
        snapshot: pinned.current,
      })
      .then(
        page => {
          if (mine !== request.current) {
            return;
          }
          pinned.current = page.snapshot.id;
          setList({
            first: page,
            rows: page.data.targets,
            nextCursor: page.data.nextCursor,
            loading: false,
            loadingMore: false,
          });
        },
        error => {
          if (mine === request.current) {
            setList({
              rows: [],
              loading: false,
              loadingMore: false,
              error: asTargetApiError(error),
            });
          }
        },
      );
  }, [api, sort, facets, pageSize, attempt]);

  // The values of the system, domain and owner facets, once per snapshot.
  const snapshotId = list.first?.snapshot.id;
  useEffect(() => {
    if (!snapshotId) {
      return undefined;
    }
    let current = true;
    setSourcesError(undefined);
    Promise.all([
      api.getOverview({ snapshot: snapshotId }),
      api.getCoverage({ snapshot: snapshotId }),
    ]).then(
      ([overview, coverage]) => {
        if (current) {
          setSources({ overview, coverage });
        }
      },
      error => {
        if (current) {
          setSourcesError(asTargetApiError(error));
        }
      },
    );
    return () => {
      current = false;
    };
  }, [api, snapshotId, attempt]);

  const { nextCursor, loading, loadingMore } = list;
  const loadMore = useCallback(() => {
    if (!nextCursor || loading || loadingMore) {
      return;
    }
    const mine = request.current;
    setList(previous => ({ ...previous, loadingMore: true }));
    api
      .listTargets({
        sort,
        ...facetQuery(facets),
        limit: pageSize,
        cursor: nextCursor,
        snapshot: pinned.current,
      })
      .then(
        page => {
          if (mine !== request.current) {
            return;
          }
          setList(previous => ({
            ...previous,
            rows: [...previous.rows, ...page.data.targets],
            nextCursor: page.data.nextCursor,
            loadingMore: false,
          }));
        },
        error => {
          if (mine === request.current) {
            // The rows already shown are dropped with the error: after a refresh they
            // belong to a snapshot the next rows would not come from.
            setList({
              rows: [],
              loading: false,
              loadingMore: false,
              error: asTargetApiError(error),
            });
          }
        },
      );
  }, [api, sort, facets, pageSize, nextCursor, loading, loadingMore]);

  /** The same requests again, on the same snapshot. */
  const retry = useCallback(() => setAttempt(n => n + 1), []);
  /** Start again on the snapshot the service serves now. */
  const reload = useCallback(() => {
    pinned.current = undefined;
    setSources(undefined);
    setList({ rows: [], loading: true, loadingMore: false });
    setAttempt(n => n + 1);
  }, []);

  return {
    sort,
    setSort,
    facets,
    setFacets,
    ...list,
    error: list.error ?? sourcesError,
    overview: sources?.overview,
    coverage: sources?.coverage,
    loadMore,
    retry,
    reload,
  };
}
