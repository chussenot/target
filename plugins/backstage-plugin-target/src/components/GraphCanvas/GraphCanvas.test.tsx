import { render, screen, waitFor } from '@testing-library/react';
import { GraphCanvas } from './GraphCanvas';

const destroy = jest.fn();
const cytoscape = jest.fn((_options: unknown) => ({ destroy }));
jest.mock('./cytoscape', () => ({
  loadCytoscape: () => Promise.resolve(cytoscape),
}));

const elements = [
  { group: 'nodes' as const, data: { id: 'a', label: 'a' } },
  { group: 'nodes' as const, data: { id: 'b', label: 'b' } },
  { group: 'edges' as const, data: { id: 'a b', source: 'a', target: 'b' } },
];

describe('GraphCanvas', () => {
  beforeEach(() => {
    destroy.mockClear();
    cytoscape.mockClear();
  });

  it('creates one instance on its container, with the elements and the dagre layout', async () => {
    render(<GraphCanvas elements={elements} label="A graph" />);

    await waitFor(() => expect(cytoscape).toHaveBeenCalledTimes(1));
    expect(cytoscape.mock.calls[0][0]).toMatchObject({
      container: screen.getByRole('img', { name: 'A graph' }),
      elements,
      layout: { name: 'dagre' },
    });
  });

  it('draws the arrow head on the side of what is required', async () => {
    render(<GraphCanvas elements={elements} label="A graph" />);

    await waitFor(() => expect(cytoscape).toHaveBeenCalledTimes(1));
    const { style } = cytoscape.mock.calls[0][0] as {
      style: { selector: string; style: Record<string, unknown> }[];
    };
    const edge = style.find(rule => rule.selector === 'edge')?.style;
    expect(edge?.['target-arrow-shape']).toBe('triangle');
    expect(edge?.['source-arrow-shape']).toBeUndefined();
  });

  // What the legend of the explorer says in words, the stylesheet draws: no meaning is
  // carried by a colour alone.
  it('draws the two sides with two line styles, and a kind with a shape', async () => {
    render(<GraphCanvas elements={elements} label="A graph" />);

    await waitFor(() => expect(cytoscape).toHaveBeenCalledTimes(1));
    const { style } = cytoscape.mock.calls[0][0] as {
      style: { selector: string; style: Record<string, unknown> }[];
    };
    const rule = (selector: string) => style.find(r => r.selector === selector)?.style;
    expect(rule('node.impact')?.['border-style']).toBe('solid');
    expect(rule('node.exposure')?.['border-style']).toBe('dashed');
    expect(rule('edge.impact')?.['line-style']).toBe('solid');
    expect(rule('edge.exposure')?.['line-style']).toBe('dashed');
    expect(rule('node')?.shape).toBe('round-rectangle');
    expect(rule('node[kind = "api"]')?.shape).toBe('hexagon');
    expect(rule('node[kind = "resource"]')?.shape).toBe('barrel');
    // A card holds its label: no arrow runs through a name.
    expect(rule('node')?.['text-valign']).toBe('center');
    expect(rule('node')?.width).toBe('label');
    expect(rule('node[box = "domain"]')?.['border-style']).toBe('dashed');
    expect(rule('edge.on-path')?.width).toBe(4);
    expect(rule('.subdued')?.opacity).toBe(0.25);
    expect(rule('edge[labelAt = "source"]')?.['source-label']).toBe('data(label)');
    expect(rule('edge[labelAt = "target"]')?.['target-label']).toBe('data(label)');
  });

  it('destroys its instance when it unmounts', async () => {
    const { unmount } = render(<GraphCanvas elements={elements} label="A graph" />);
    await waitFor(() => expect(cytoscape).toHaveBeenCalledTimes(1));

    unmount();

    expect(destroy).toHaveBeenCalledTimes(1);
  });

  it('replaces its instance when the elements change', async () => {
    const { rerender } = render(<GraphCanvas elements={elements} label="A graph" />);
    await waitFor(() => expect(cytoscape).toHaveBeenCalledTimes(1));

    rerender(<GraphCanvas elements={elements.slice(0, 1)} label="A graph" />);

    await waitFor(() => expect(cytoscape).toHaveBeenCalledTimes(2));
    expect(destroy).toHaveBeenCalledTimes(1);
  });

  it('creates nothing when it unmounts before the library is loaded', async () => {
    const { unmount } = render(<GraphCanvas elements={elements} label="A graph" />);
    unmount();
    await Promise.resolve();

    expect(cytoscape).not.toHaveBeenCalled();
  });
});
