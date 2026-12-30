import type { WhatIfRequest } from '../../../api';

/** The most removals of one what-if, entities and edges together: the limit of the API. */
export const MAX_REMOVALS = 50;

/**
 * What a what-if removes: the selected target, always, and the entities and the declared
 * dependency edges the user added to it.
 */
export type Removals = { target: string; nodes: string[]; edges: string[] };

export type RemovalKind = 'node' | 'edge';

/** The removals of a what-if that was just opened: the target alone. */
export function removalsOf(target: string): Removals {
  return { target, nodes: [], edges: [] };
}

export function removalCount(removals: Removals): number {
  return 1 + removals.nodes.length + removals.edges.length;
}

/**
 * The removals with one more, or the reason it was refused, in words. The limit is checked
 * here, before any request: a fifty-first removal never reaches the API.
 */
export function addRemoval(
  removals: Removals,
  kind: RemovalKind,
  value: string,
): { removals: Removals } | { refused: string } {
  const added = value.trim();
  if (!added) {
    return {
      refused:
        kind === 'node'
          ? 'Enter an entity ref, such as component:default/name.'
          : 'Enter an edge id, as the dossier writes it: source, class, target.',
    };
  }
  const held = kind === 'node' ? [removals.target, ...removals.nodes] : removals.edges;
  if (held.includes(added)) {
    return { refused: 'Already in the removals.' };
  }
  if (removalCount(removals) >= MAX_REMOVALS) {
    return {
      refused: `A what-if takes at most ${MAX_REMOVALS} removals, entities and edges together: this one was not added.`,
    };
  }
  return {
    removals:
      kind === 'node'
        ? { ...removals, nodes: [...removals.nodes, added] }
        : { ...removals, edges: [...removals.edges, added] },
  };
}

/** The removals without one that was added. The target stays. */
export function dropRemoval(
  removals: Removals,
  kind: RemovalKind,
  value: string,
): Removals {
  return kind === 'node'
    ? { ...removals, nodes: removals.nodes.filter(node => node !== value) }
    : { ...removals, edges: removals.edges.filter(edge => edge !== value) };
}

/** The request of a what-if for these removals, on the snapshot the view is pinned to. */
export function whatIfQuery(removals: Removals, snapshot: string): WhatIfRequest {
  return {
    remove: [removals.target, ...removals.nodes],
    removeEdge: removals.edges,
    snapshot,
  };
}
