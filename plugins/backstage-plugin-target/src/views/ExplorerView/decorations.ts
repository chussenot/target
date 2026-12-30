import type { Decoration } from '../../components/GraphCanvas';
import type { PathResult } from '../../api';
import { edgeSide, pathElements, type Canvas, type Side } from './canvas';

/**
 * How each drawn element looks beyond what it is: the selected entity, its two sides, and
 * the path that was asked for. While a path is highlighted everything else is subdued, and
 * the two sides are not drawn: one reading at a time.
 */
export function decorationsOf(
  canvas: Canvas,
  nodeSides: Map<string, Side>,
  path: PathResult | undefined,
): Map<string, Decoration[]> {
  const result = new Map<string, Decoration[]>();
  const onPath = pathElements(path);
  const highlighting = onPath.nodes.size > 0;
  for (const node of canvas.nodes) {
    const side = nodeSides.get(node.ref);
    const decorations: Decoration[] = [];
    if (side === 'selected') {
      decorations.push('selected');
    }
    if (highlighting) {
      decorations.push(onPath.nodes.has(node.ref) ? 'on-path' : 'subdued');
    } else if (side === 'impact' || side === 'both') {
      decorations.push('impact');
    } else if (side === 'exposure') {
      decorations.push('exposure');
    }
    result.set(node.ref, decorations);
  }
  for (const edge of canvas.edges) {
    if (highlighting) {
      result.set(edge.id, [onPath.edges.has(edge.id) ? 'on-path' : 'subdued']);
    } else {
      const side = edgeSide(edge, nodeSides);
      result.set(edge.id, side === 'none' ? [] : [side]);
    }
  }
  return result;
}
