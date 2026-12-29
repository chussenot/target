import type { GraphEdge, GraphNode, Neighborhood, PathResult } from '../../api';

/**
 * One entity on the canvas. `record` is what the API said of it in a neighbourhood; an
 * entity known only from a path answer has none, and its kind and name are read from its ref.
 */
export type DrawnNode = Pick<
  GraphNode,
  'ref' | 'kind' | 'name' | 'title' | 'system' | 'domain' | 'excludedType'
> & {
  /**
   * How many neighbours of the entity are not drawn, in the direction and the classes asked:
   * the count of the API, less those that later answers drew. Unknown for an entity known
   * only from a path.
   */
  hiddenNeighbors?: number;
  /** The answer the count is read from. */
  basis?: Basis;
  record?: GraphNode;
};

/**
 * A hidden-neighbour count as an answer gave it: the count, the entities that answer
 * returned, and the direction and classes it counted in. The API counts the distinct
 * entities joined to this one by an edge of those classes, in that direction, that the
 * answer does not return.
 */
export type Basis = {
  count: number;
  returned: ReadonlySet<string>;
  direction: Neighborhood['query']['direction'];
  classes: ReadonlySet<string>;
};

/**
 * What the explorer draws: the union of the neighbourhoods and paths the API returned for one
 * snapshot. The browser never holds more of the graph than this.
 */
export type Canvas = {
  /** By ref. */
  nodes: readonly DrawnNode[];
  /** By id. Each goes from the entity that requires to the entity that is required. */
  edges: readonly GraphEdge[];
  /**
   * What each neighbourhood answer said it left out, by the entity it was centred on: its
   * truncation marker, and the declared dependency edges between returned entities that
   * the cap on its elements cut. The same answer added twice counts once.
   */
  answers: Readonly<Record<string, { truncated: boolean; hiddenEdges: number }>>;
};

export const EMPTY_CANVAS: Canvas = { nodes: [], edges: [], answers: {} };

const byRef = (a: DrawnNode, b: DrawnNode) => (a.ref < b.ref ? -1 : Number(a.ref > b.ref));
const byId = (a: GraphEdge, b: GraphEdge) => (a.id < b.id ? -1 : Number(a.id > b.id));

function drawn(node: GraphNode): DrawnNode {
  return {
    ref: node.ref,
    kind: node.kind,
    name: node.name,
    title: node.title,
    system: node.system,
    domain: node.domain,
    excludedType: node.excludedType,
    record: node,
  };
}

/**
 * The neighbours of each entity that its basis counted as hidden and that are drawn now: the
 * other ends of the drawn edges of the counted classes and direction that the answer of the
 * basis did not return. Only edges on the canvas are read, so nothing is taken off a count
 * that the API did not put in it.
 */
function recount(nodes: Map<string, DrawnNode>, edges: Iterable<GraphEdge>): DrawnNode[] {
  const since = new Map<string, Set<string>>();
  const note = (ref: string, other: string, asDependent: boolean, edge: GraphEdge) => {
    const basis = nodes.get(ref)?.basis;
    if (
      !basis ||
      basis.returned.has(other) ||
      !basis.classes.has(edge.class) ||
      (basis.direction === 'dependents' && !asDependent) ||
      (basis.direction === 'dependencies' && asDependent)
    ) {
      return;
    }
    since.set(ref, (since.get(ref) ?? new Set()).add(other));
  };
  for (const edge of edges) {
    // The source requires the target: it is a dependent of the target.
    note(edge.target, edge.source, true, edge);
    note(edge.source, edge.target, false, edge);
  }
  return [...nodes.values()]
    .map(node =>
      node.basis
        ? {
            ...node,
            hiddenNeighbors: Math.max(0, node.basis.count - (since.get(node.ref)?.size ?? 0)),
          }
        : node,
    )
    .sort(byRef);
}

/**
 * The canvas with a neighbourhood of the API added. Nothing already drawn is removed. The
 * hidden-neighbour count of an entity is the count of the answer that returned it, less the
 * neighbours drawn since; of two answers for one entity, the lower count is kept.
 */
export function addNeighborhood(canvas: Canvas, answer: Neighborhood): Canvas {
  const nodes = new Map(canvas.nodes.map(node => [node.ref, node]));
  const returned = new Set(answer.nodes.map(node => node.ref));
  const classes = new Set<string>(answer.query.classes);
  for (const node of answer.nodes) {
    const known = nodes.get(node.ref)?.basis;
    const basis: Basis = {
      count: node.hiddenNeighbors,
      returned,
      direction: answer.query.direction,
      classes,
    };
    nodes.set(node.ref, {
      ...drawn(node),
      basis: known && known.count < basis.count ? known : basis,
    });
  }
  const edges = new Map(canvas.edges.map(edge => [edge.id, edge]));
  for (const edge of answer.edges) {
    edges.set(edge.id, edge);
  }
  return {
    nodes: recount(nodes, edges.values()),
    edges: [...edges.values()].sort(byId),
    answers: {
      ...canvas.answers,
      [answer.query.ref]: { truncated: answer.truncated, hiddenEdges: answer.hiddenEdges },
    },
  };
}

/** The kind and the name an entity ref states, for an entity nothing else is known of. */
function fromRef(ref: string): { kind: string; name: string } {
  const parts = /^([^:/]+):(?:[^/]+)\/(.+)$/.exec(ref);
  return parts ? { kind: parts[1], name: parts[2] } : { kind: '', name: ref };
}

/** An edge id is `source class target`: the three parts, or nothing for another text. */
function edgeOf(id: string): GraphEdge | undefined {
  const parts = id.split(' ');
  if (parts.length !== 3) {
    return undefined;
  }
  const [source, edgeClass, target] = parts;
  return { id, source, target, class: edgeClass as GraphEdge['class'] };
}

/**
 * The canvas with the nodes and edges of a path answer added when absent. A path names its
 * nodes by ref only: an entity that was not drawn yet is drawn with its ref and nothing else,
 * until an expansion reads its record.
 */
export function addPath(canvas: Canvas, path: PathResult): Canvas {
  if (!path.found) {
    return canvas;
  }
  const nodes = new Map(canvas.nodes.map(node => [node.ref, node]));
  for (const step of path.nodes ?? []) {
    if (!nodes.has(step.ref)) {
      nodes.set(step.ref, {
        ref: step.ref,
        ...fromRef(step.ref),
        title: null,
        system: null,
        domain: null,
        excludedType: step.excludedType,
      });
    }
  }
  const edges = new Map(canvas.edges.map(edge => [edge.id, edge]));
  for (const id of path.edgeIds ?? []) {
    const edge = edgeOf(id);
    if (edge && !edges.has(id) && nodes.has(edge.source) && nodes.has(edge.target)) {
      edges.set(id, edge);
    }
  }
  return {
    nodes: recount(nodes, edges.values()),
    edges: [...edges.values()].sort(byId),
    answers: canvas.answers,
  };
}

/** The number of elements drawn, nodes plus edges. */
export function elementCount(canvas: Canvas): number {
  return canvas.nodes.length + canvas.edges.length;
}

/** What the canvas does not show, as the API counted it. */
export type Partial = {
  /** The entities drawn that have neighbours not shown. */
  nodesWithHidden: number;
  /** The entities a path added by their ref alone: their neighbours were never read. */
  unread: number;
  /** Edges between returned entities that the answers cut, added up over the answers. */
  hiddenEdges: number;
};

/**
 * What is left out of the canvas, or nothing when no answer carried a truncation marker and
 * every entity was read. The canvas is never called complete while this is defined, and
 * nowhere is it called complete otherwise: nothing is said.
 */
export function partial(canvas: Canvas): Partial | undefined {
  const answers = Object.values(canvas.answers);
  const marked = answers.some(answer => answer.truncated);
  const left = {
    nodesWithHidden: marked
      ? canvas.nodes.filter(node => (node.hiddenNeighbors ?? 0) > 0).length
      : 0,
    unread: canvas.nodes.filter(node => node.hiddenNeighbors === undefined).length,
    hiddenEdges: answers.reduce((sum, answer) => sum + answer.hiddenEdges, 0),
  };
  return left.nodesWithHidden + left.unread + left.hiddenEdges > 0 ? left : undefined;
}

/**
 * Where a drawn entity stands to the selected one, along the edges drawn:
 *
 * - `impact`: it requires the selected entity, directly or through a chain.
 * - `exposure`: the selected entity requires it, directly or through a chain.
 * - `both`: each requires the other: a cycle of declared dependencies.
 * - `none`: no chain of drawn edges joins them in either direction. Edges that are not drawn
 *   may still do.
 */
export type Side = 'selected' | 'impact' | 'exposure' | 'both' | 'none';

function reach(start: string, next: Map<string, string[]>): Set<string> {
  const seen = new Set([start]);
  const queue = [start];
  for (let at = queue.shift(); at !== undefined; at = queue.shift()) {
    for (const neighbour of next.get(at) ?? []) {
      if (!seen.has(neighbour)) {
        seen.add(neighbour);
        queue.push(neighbour);
      }
    }
  }
  seen.delete(start);
  return seen;
}

/**
 * The side of every drawn entity to `selected`. Only the edges drawn are followed, each along
 * its direction: this sorts what is on the canvas and says nothing of the rest of the catalog.
 */
export function sides(canvas: Canvas, selected: string | undefined): Map<string, Side> {
  const result = new Map<string, Side>();
  if (!selected || !canvas.nodes.some(node => node.ref === selected)) {
    return result;
  }
  const requires = new Map<string, string[]>();
  const requiredBy = new Map<string, string[]>();
  for (const edge of canvas.edges) {
    requires.set(edge.source, [...(requires.get(edge.source) ?? []), edge.target]);
    requiredBy.set(edge.target, [...(requiredBy.get(edge.target) ?? []), edge.source]);
  }
  const exposure = reach(selected, requires);
  const impact = reach(selected, requiredBy);
  for (const node of canvas.nodes) {
    if (node.ref === selected) {
      result.set(node.ref, 'selected');
    } else if (impact.has(node.ref) && exposure.has(node.ref)) {
      result.set(node.ref, 'both');
    } else if (impact.has(node.ref)) {
      result.set(node.ref, 'impact');
    } else if (exposure.has(node.ref)) {
      result.set(node.ref, 'exposure');
    } else {
      result.set(node.ref, 'none');
    }
  }
  return result;
}

/** The side of a drawn edge to the selected entity, from the sides of its two ends. */
export function edgeSide(
  edge: GraphEdge,
  nodeSides: Map<string, Side>,
): 'impact' | 'exposure' | 'none' {
  const source = nodeSides.get(edge.source);
  const target = nodeSides.get(edge.target);
  const on = (side: Side | undefined, wanted: Side) =>
    side === wanted || side === 'both' || side === 'selected';
  // The selected entity is on both sides: an edge that touches it is told by its other end.
  if (source === 'selected' && target === 'selected') {
    return 'none';
  }
  if (on(source, 'impact') && on(target, 'impact')) {
    return 'impact';
  }
  if (on(source, 'exposure') && on(target, 'exposure')) {
    return 'exposure';
  }
  return 'none';
}

/** The nodes and the edges a found path goes through. Empty when there is none. */
export function pathElements(path: PathResult | undefined): {
  nodes: Set<string>;
  edges: Set<string>;
} {
  if (!path?.found) {
    return { nodes: new Set(), edges: new Set() };
  }
  return {
    nodes: new Set((path.nodes ?? []).map(step => step.ref)),
    edges: new Set(path.edgeIds ?? []),
  };
}
