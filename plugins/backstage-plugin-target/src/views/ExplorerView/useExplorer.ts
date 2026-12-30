import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type {
  DependencyClass,
  Direction,
  PathResult,
  Provenance,
  Target,
  TargetApi,
  TargetApiError,
} from '../../api';
import { asTargetApiError } from '../../hooks/useRequest';
import { addNeighborhood, addPath, EMPTY_CANVAS, type Canvas } from './canvas';
import { ALL_CLASSES } from './explorerText';

/** What is asked of the API for a neighbourhood, beside its centre. */
export type Settings = {
  direction: Direction;
  classes: readonly DependencyClass[];
  depth: number;
};

export const DEFAULT_SETTINGS: Settings = {
  direction: 'both',
  classes: ALL_CLASSES,
  depth: 1,
};

/** The rows one search asks for. What matches beyond them is counted, not listed. */
export const SEARCH_LIMIT = 10;

/** The canvas of the explorer: on its way, drawn, or failed. */
export type View =
  | { status: 'loading' }
  /** No class is chosen: there is nothing to ask the API for. */
  | { status: 'no-classes' }
  | { status: 'failed'; error: TargetApiError }
  | {
      status: 'ready';
      /** The snapshot and the exclusions of the first answer: every later request names it. */
      provenance: Provenance;
      /** The centre, as the API writes its ref. */
      centre: string;
      canvas: Canvas;
    };

/** One request made from the canvas, beside it: an expansion or a path. */
export type Action =
  | { status: 'idle' }
  | { status: 'loading' }
  | { status: 'failed'; error: TargetApiError };

export type PathState = {
  from?: string;
  to?: string;
  /** The answer of the API for `from` and `to`, found or not. */
  result?: PathResult;
};

/** The parameters of a neighbourhood request. The classes are named only when one is left out. */
function neighborhoodQuery(
  ref: string,
  settings: Settings,
  depth: number,
  snapshot: string | undefined,
) {
  return {
    ref,
    depth,
    direction: settings.direction,
    classes:
      settings.classes.length === ALL_CLASSES.length
        ? undefined
        : [...settings.classes],
    snapshot,
  };
}

/**
 * The neighbourhood the explorer draws around `entityRef`, and what is added to it.
 *
 * The hook owns every request of the canvas and the snapshot they are pinned to: the one the
 * address names, else the one of the first answer. A change of the centre, of the direction,
 * of the classes or of the depth asks the API again and starts the canvas over; an expansion
 * and a path ask the API too and add to it. The browser never holds more of the graph than
 * those answers.
 *
 * When the service no longer holds the snapshot, the canvas is dropped with the error:
 * nothing of two snapshots is ever drawn together. `reload` forgets the pinned snapshot.
 */
export function useExplorer(
  api: TargetApi,
  entityRef: string,
  addressSnapshot: string | undefined,
) {
  const [settings, setSettings] = useState<Settings>(DEFAULT_SETTINGS);
  const [attempt, setAttempt] = useState(0);
  const [view, setView] = useState<View>({ status: 'loading' });
  const [selected, setSelected] = useState<string>();
  const [expansion, setExpansion] = useState<Action>({ status: 'idle' });
  const [path, setPath] = useState<PathState>({});
  const [pathRequest, setPathRequest] = useState<Action>({ status: 'idle' });
  /** The snapshot of the first answer, until a reload. */
  const pinned = useRef<string>();
  /** Counts the canvases: an answer for an earlier one is dropped. */
  const generation = useRef(0);

  const snapshotNow = useCallback(
    () => addressSnapshot ?? pinned.current,
    [addressSnapshot],
  );

  useEffect(() => {
    const mine = ++generation.current;
    setSelected(undefined);
    setExpansion({ status: 'idle' });
    setPath({});
    setPathRequest({ status: 'idle' });
    if (settings.classes.length === 0) {
      setView({ status: 'no-classes' });
      return;
    }
    setView({ status: 'loading' });
    api
      .getNeighborhood(
        neighborhoodQuery(entityRef, settings, settings.depth, snapshotNow()),
      )
      .then(
        answer => {
          if (mine !== generation.current) {
            return;
          }
          pinned.current = answer.snapshot.id;
          setView({
            status: 'ready',
            provenance: { snapshot: answer.snapshot, analysis: answer.analysis },
            centre: answer.data.query.ref,
            canvas: addNeighborhood(EMPTY_CANVAS, answer.data),
          });
          setSelected(answer.data.query.ref);
        },
        error => {
          if (mine === generation.current) {
            setView({ status: 'failed', error: asTargetApiError(error) });
          }
        },
      );
  }, [api, entityRef, settings, snapshotNow, attempt]);

  /**
   * A failure of a request made from the canvas. A snapshot that is gone takes the canvas
   * with it; any other failure is shown beside the canvas, which is still what the pinned
   * snapshot holds.
   */
  const failed = useCallback(
    (error: unknown, set: (action: Action) => void) => {
      const problem = asTargetApiError(error);
      if (problem.kind === 'stale') {
        generation.current++;
        setView({ status: 'failed', error: problem });
        set({ status: 'idle' });
      } else {
        set({ status: 'failed', error: problem });
      }
    },
    [],
  );

  /** Asks the API for the neighbours of a drawn entity and adds them to the canvas. */
  const expand = useCallback(
    (ref: string) => {
      const mine = generation.current;
      setExpansion({ status: 'loading' });
      api.getNeighborhood(neighborhoodQuery(ref, settings, 1, snapshotNow())).then(
        answer => {
          if (mine !== generation.current) {
            return;
          }
          setView(current =>
            current.status === 'ready'
              ? { ...current, canvas: addNeighborhood(current.canvas, answer.data) }
              : current,
          );
          setExpansion({ status: 'idle' });
        },
        error => {
          if (mine === generation.current) {
            failed(error, setExpansion);
          }
        },
      );
    },
    [api, settings, snapshotNow, failed],
  );

  /** Names one end of the path to ask for. A new end forgets the answer for the old pair. */
  const setPathEnd = useCallback((end: 'from' | 'to', ref: string) => {
    setPath(current => ({ ...current, [end]: ref, result: undefined }));
    setPathRequest({ status: 'idle' });
  }, []);

  const clearPath = useCallback(() => {
    setPath({});
    setPathRequest({ status: 'idle' });
  }, []);

  const { from, to } = path;
  /** Asks the API for the declared dependency path from `from` to `to`, and draws it. */
  const findPath = useCallback(() => {
    if (!from || !to) {
      return;
    }
    const mine = generation.current;
    setPathRequest({ status: 'loading' });
    api.getPath({ from, to, snapshot: snapshotNow() }).then(
      answer => {
        if (mine !== generation.current) {
          return;
        }
        setView(current =>
          current.status === 'ready'
            ? { ...current, canvas: addPath(current.canvas, answer.data) }
            : current,
        );
        setPath(current => ({ ...current, result: answer.data }));
        setPathRequest({ status: 'idle' });
      },
      error => {
        if (mine === generation.current) {
          failed(error, setPathRequest);
        }
      },
    );
  }, [api, from, to, snapshotNow, failed]);

  /** The same request again, on the same snapshot. */
  const retry = useCallback(() => setAttempt(n => n + 1), []);
  /** Forget the pinned snapshot: the next request is answered from the one served now. */
  const reload = useCallback(() => {
    pinned.current = undefined;
    setAttempt(n => n + 1);
  }, []);

  return {
    view,
    settings,
    setSettings,
    selected,
    select: setSelected,
    expansion,
    expand,
    path,
    pathRequest,
    setPathEnd,
    clearPath,
    findPath,
    retry,
    reload,
    /** The snapshot a link out of the view should name: the one everything shown is from. */
    snapshot: view.status === 'ready' ? view.provenance.snapshot.id : addressSnapshot,
  };
}

/** The search of the explorer: not asked, on its way, answered, or failed. */
export type SearchState =
  | { status: 'idle' }
  | { status: 'loading'; text: string }
  | {
      status: 'ready';
      text: string;
      /** The first matches, in the order of the API. */
      targets: Target[];
      /** How many targets match in all. */
      matched: number;
    }
  | { status: 'failed'; text: string; error: TargetApiError };

/**
 * The search field of the explorer: the targets whose name or title holds a text, asked of
 * the targets endpoint on the snapshot of the view. Nothing is searched in the browser.
 */
export function useEntitySearch(api: TargetApi, snapshot: string | undefined) {
  const [state, setState] = useState<SearchState>({ status: 'idle' });
  const request = useRef(0);

  const search = useCallback(
    (text: string) => {
      const mine = ++request.current;
      const q = text.trim();
      if (!q) {
        setState({ status: 'idle' });
        return;
      }
      setState({ status: 'loading', text: q });
      api.listTargets({ q, limit: SEARCH_LIMIT, snapshot }).then(
        answer => {
          if (mine === request.current) {
            setState({
              status: 'ready',
              text: q,
              targets: answer.data.targets,
              matched: answer.data.matched,
            });
          }
        },
        error => {
          if (mine === request.current) {
            setState({ status: 'failed', text: q, error: asTargetApiError(error) });
          }
        },
      );
    },
    [api, snapshot],
  );
  const clear = useCallback(() => {
    request.current++;
    setState({ status: 'idle' });
  }, []);

  return useMemo(() => ({ state, search, clear }), [state, search, clear]);
}
