import type { ElementDefinition } from 'cytoscape';
import type { GraphEdge, GraphNode } from '../../api';
import { displayName, shortRef } from '../entityText';

/** What is read of an entity to draw it. A node of the API has all of it. */
export type ElementNode = Pick<GraphNode, 'ref' | 'kind' | 'name' | 'title'> &
  Partial<Pick<GraphNode, 'system' | 'domain' | 'excludedType'>> & {
    hiddenNeighbors?: number;
  };

/** How a neighbourhood is drawn. Presentation only: no option adds or removes an edge. */
export type ElementOptions = {
  /**
   * Draw each declared system as a box around its entities, and each domain as a box
   * around its systems. A box is never the end of an edge. Up to `BOX_LIMIT` entities.
   */
  grouped?: boolean;
};

/** The words an edge class is written with, on the canvas and beside it. */
export const CLASS_WORDS: Record<string, string> = {
  technical: 'technical',
  infrastructure: 'infrastructure',
  'api-consumption': 'API consumption',
  'api-provision': 'API provision',
};

/** The words for a dependency class, or the class as the API wrote it. */
export function classWords(edgeClass: string): string {
  return CLASS_WORDS[edgeClass] ?? edgeClass;
}

/**
 * The most entities a canvas draws boxes around. Beyond it a layer is folded into rows and
 * the boxes of systems that span several rows and layers would overlap one another, which
 * reads as one system inside another: no box is drawn, and the view says so.
 */
export const BOX_LIMIT = 60;

/** Whether the boxes of systems and domains are drawn for this many entities. */
export function boxesDrawn(grouped: boolean, entities: number): boolean {
  return grouped && entities <= BOX_LIMIT;
}

/** The id of the box of a system or of a domain. An entity ref holds no space: no clash. */
export function groupId(kind: 'system' | 'domain', ref: string): string {
  return `${kind} box ${ref}`;
}

function nodeLabel(node: ElementNode): string {
  const lines = [displayName(node)];
  if (node.excludedType) {
    lines.push('(excluded type)');
  }
  if ((node.hiddenNeighbors ?? 0) > 0) {
    lines.push(`+${node.hiddenNeighbors} not shown`);
  }
  return lines.join('\n');
}

/**
 * The Cytoscape elements of a neighbourhood. One node per entity and one edge per declared
 * dependency, drawn from the entity that requires (`source`) to the entity that is required
 * (`target`), as the API returns them: no edge is added, reversed or redirected here. A node
 * with neighbours the answer left out says how many in its label; an edge says "requires"
 * and its class, near the end where fewer arrows meet.
 *
 * With `grouped`, the systems and domains the entities declare become boxes around them.
 * Ownership is never drawn: an owner is an attribute, read beside the canvas.
 */
export function toElements(
  nodes: readonly ElementNode[],
  edges: readonly GraphEdge[],
  centre?: string,
  options: ElementOptions = {},
): ElementDefinition[] {
  const boxes: ElementDefinition[] = [];
  const boxed = boxesDrawn(Boolean(options.grouped), nodes.length);
  if (boxed) {
    const systems = new Map<string, string | null>();
    for (const node of nodes) {
      if (node.system && !systems.has(node.system)) {
        systems.set(node.system, node.domain ?? null);
      }
    }
    const domains = new Set(
      [...systems.values()].filter((domain): domain is string => Boolean(domain)),
    );
    for (const domain of [...domains].sort()) {
      boxes.push({
        group: 'nodes',
        data: {
          id: groupId('domain', domain),
          label: `Domain ${shortRef(domain, 'domain')}`,
          box: 'domain',
        },
      });
    }
    for (const [system, domain] of [...systems].sort()) {
      boxes.push({
        group: 'nodes',
        data: {
          id: groupId('system', system),
          label: `System ${shortRef(system, 'system')}`,
          box: 'system',
          ...(domain ? { parent: groupId('domain', domain) } : {}),
        },
      });
    }
  }
  // An edge is labelled at its end with the fewer edges of its direction: where several
  // arrows meet at one entity, their labels would lie on one another.
  const outgoing = new Map<string, number>();
  const incoming = new Map<string, number>();
  for (const edge of edges) {
    outgoing.set(edge.source, (outgoing.get(edge.source) ?? 0) + 1);
    incoming.set(edge.target, (incoming.get(edge.target) ?? 0) + 1);
  }
  return [
    ...boxes,
    ...nodes.map(node => ({
      group: 'nodes' as const,
      data: {
        id: node.ref,
        label: nodeLabel(node),
        kind: node.kind,
        hiddenNeighbors: node.hiddenNeighbors ?? 0,
        excludedType: Boolean(node.excludedType),
        // An attribute, read by the layout to keep the entities of a system side by side.
        system: node.system ?? null,
        ...(boxed && node.system
          ? { parent: groupId('system', node.system) }
          : {}),
      },
      classes: node.ref === centre ? 'centre' : undefined,
    })),
    ...edges.map(edge => ({
      group: 'edges' as const,
      data: {
        id: edge.id,
        source: edge.source,
        target: edge.target,
        class: edge.class,
        label: `requires (${classWords(edge.class)})`,
        labelAt:
          (outgoing.get(edge.source) ?? 0) <= (incoming.get(edge.target) ?? 0)
            ? 'source'
            : 'target',
      },
    })),
  ];
}
