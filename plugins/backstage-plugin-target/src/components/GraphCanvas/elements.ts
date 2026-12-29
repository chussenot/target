import type { ElementDefinition } from 'cytoscape';
import type { GraphEdge, GraphNode } from '../../api';
import { displayName } from '../entityText';

/**
 * The Cytoscape elements of a neighbourhood. One node per entity and one edge per declared
 * dependency, drawn from the entity that requires (`source`) to the entity that is required
 * (`target`), as the API returns them: nothing is added, reversed or grouped here. A node
 * with neighbours the answer left out says how many in its label.
 */
export function toElements(
  nodes: readonly GraphNode[],
  edges: readonly GraphEdge[],
  centre?: string,
): ElementDefinition[] {
  return [
    ...nodes.map(node => ({
      group: 'nodes' as const,
      data: {
        id: node.ref,
        label:
          node.hiddenNeighbors > 0
            ? `${displayName(node)}\n+${node.hiddenNeighbors} not shown`
            : displayName(node),
        kind: node.kind,
        hiddenNeighbors: node.hiddenNeighbors,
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
      },
    })),
  ];
}
