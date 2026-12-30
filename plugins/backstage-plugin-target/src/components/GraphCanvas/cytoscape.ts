import type cytoscape from 'cytoscape';

let loading: Promise<typeof cytoscape> | undefined;

/**
 * Cytoscape.js with the dagre layout registered, fetched when the first canvas is drawn: the
 * library is in no bundle a page without a graph loads.
 */
export function loadCytoscape(): Promise<typeof cytoscape> {
  loading ??= Promise.all([import('cytoscape'), import('cytoscape-dagre')]).then(
    ([core, dagre]) => {
      core.default.use(dagre.default);
      return core.default;
    },
  );
  return loading;
}
