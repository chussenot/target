import { Text } from '@backstage/ui';
import type { CSSProperties } from 'react';
import type { PathResult } from '../../api';
import { classWords } from '../../components/GraphCanvas';
import { declaredOrNot } from '../../components';
import { pathElements, type Canvas, type Side } from './canvas';
import { hiddenText, nodeName, sideText } from './explorerText';

const cell: CSSProperties = {
  textAlign: 'left',
  verticalAlign: 'top',
  padding: 'var(--bui-space-1) var(--bui-space-3) var(--bui-space-1) 0',
  fontSize: 'var(--bui-font-size-2, 0.875rem)',
  overflowWrap: 'anywhere',
};
// The rows hold buttons: the keyboard scrolls the list by moving through them.
const scroll: CSSProperties = {
  maxHeight: 420,
  overflow: 'auto',
  border: '1px solid var(--bui-border-1, currentColor)',
  borderRadius: 'var(--bui-radius-2, 4px)',
  padding: 'var(--bui-space-2)',
};
/** Up to this many edges the list of edges is open; a longer one opens on demand. */
const OPEN_EDGES = 30;
/** A button that reads as the name it carries: the way to select an entity without a pointer. */
const nameButton: CSSProperties = {
  font: 'inherit',
  color: 'inherit',
  background: 'none',
  border: 'none',
  padding: 0,
  textAlign: 'left',
  textDecoration: 'underline',
  cursor: 'pointer',
};

/**
 * The canvas as text: every entity drawn and every declared dependency drawn, in two tables.
 * A canvas cannot be read by a screen reader or reached with the keyboard; these tables hold
 * the same neighbourhood, and the name of an entity selects it as a tap on its node does.
 * Each fact the picture carries by a shape, a line or a colour is a word here.
 */
export function NeighborhoodText(props: {
  canvas: Canvas;
  centre: string;
  selected?: string;
  sides: Map<string, Side>;
  path?: PathResult;
  onSelect: (entityRef: string) => void;
}) {
  const { canvas, centre, selected, sides, path, onSelect } = props;
  const selectedNode = canvas.nodes.find(node => node.ref === selected);
  const selectedName = selectedNode ? nodeName(selectedNode) : '';
  const onPath = pathElements(path);
  const names = new Map(canvas.nodes.map(node => [node.ref, nodeName(node)]));

  return (
    <section
      aria-labelledby="target-explorer-text-heading"
      data-testid="target-explorer-text"
      style={{ display: 'flex', flexDirection: 'column', gap: 'var(--bui-space-2)' }}
    >
      <Text as="h3" variant="title-x-small" id="target-explorer-text-heading">
        The same neighborhood as text
      </Text>
      <Text as="p" variant="body-small" color="secondary">
        Everything the canvas draws, for a screen reader and the keyboard. The
        name of an entity selects it.
      </Text>
      <div style={scroll}>
        <table aria-label="Entities drawn" style={{ borderCollapse: 'collapse' }}>
          <thead>
            <tr>
              {[
                'Entity',
                'Kind',
                'Declared system',
                'Declared owner',
                'To the selected entity',
                'Neighbors not drawn',
              ].map(heading => (
                <th key={heading} scope="col" style={cell}>
                  {heading}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {canvas.nodes.map(node => (
              <tr key={node.ref}>
                <th scope="row" style={{ ...cell, fontWeight: 'normal' }}>
                  <button
                    type="button"
                    style={nameButton}
                    aria-pressed={node.ref === selected}
                    onClick={() => onSelect(node.ref)}
                  >
                    {nodeName(node)}
                  </button>
                  {node.ref === centre && ' (the centre)'}
                  {node.excludedType && ' (excluded type)'}
                  {onPath.nodes.has(node.ref) && ' (on the path)'}
                  <br />
                  <code>{node.ref}</code>
                </th>
                <td style={cell}>{node.kind}</td>
                <td style={cell}>
                  {node.record ? declaredOrNot(node.record.system) : 'not read yet'}
                </td>
                <td style={cell}>
                  {node.record ? declaredOrNot(node.record.owner) : 'not read yet'}
                </td>
                <td style={cell}>{sideText(sides.get(node.ref), selectedName)}</td>
                <td style={cell}>{hiddenText(node.hiddenNeighbors)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <details open={canvas.edges.length <= OPEN_EDGES}>
        <summary style={{ cursor: 'pointer', fontSize: 'var(--bui-font-size-2, 0.875rem)' }}>
          {canvas.edges.length} declared dependency{' '}
          {canvas.edges.length === 1 ? 'edge' : 'edges'} drawn, each said with
          "requires"
        </summary>
        {canvas.edges.length === 0 ? (
          <Text as="p" variant="body-small">
            No declared dependency edge is drawn.
          </Text>
        ) : (
          <table
            aria-label="Declared dependencies drawn"
            style={{ borderCollapse: 'collapse' }}
          >
            <thead>
              <tr>
                {['Entity that requires', '', 'Entity that is required', 'Class'].map(
                  (heading, index) => (
                    <th key={heading || index} scope="col" style={cell}>
                      {heading}
                    </th>
                  ),
                )}
              </tr>
            </thead>
            <tbody>
              {canvas.edges.map(edge => (
                <tr key={edge.id}>
                  <td style={cell}>
                    {names.get(edge.source) ?? edge.source}
                    <br />
                    <code>{edge.source}</code>
                  </td>
                  <td style={{ ...cell, whiteSpace: 'nowrap' }}>requires</td>
                  <td style={cell}>
                    {names.get(edge.target) ?? edge.target}
                    <br />
                    <code>{edge.target}</code>
                  </td>
                  <td style={cell}>
                    {classWords(edge.class)}
                    {onPath.edges.has(edge.id) && ' (on the path)'}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </details>
    </section>
  );
}
