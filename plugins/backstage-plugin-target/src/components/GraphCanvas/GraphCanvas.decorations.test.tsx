import { act, render, waitFor } from '@testing-library/react';
import { canvas, created, reset } from '../../__testUtils__/fakeCytoscape';
import { GraphCanvas, type Decoration } from './GraphCanvas';

jest.mock('./cytoscape', () =>
  jest.requireActual('../../__testUtils__/fakeCytoscape').fakeCytoscapeModule(),
);

const elements = [
  { group: 'nodes' as const, data: { id: 'box', label: 'System x', box: 'system' } },
  { group: 'nodes' as const, data: { id: 'a', label: 'a', parent: 'box' } },
  { group: 'nodes' as const, data: { id: 'b', label: 'b' } },
  { group: 'edges' as const, data: { id: 'a b', source: 'a', target: 'b' } },
];
const decorations = (entries: [string, Decoration[]][]) => new Map(entries);

describe('GraphCanvas, decorated', () => {
  beforeEach(reset);

  it('puts the decorations on the elements when the graph is drawn', async () => {
    render(
      <GraphCanvas
        elements={elements}
        label="A graph"
        decorations={decorations([
          ['a', ['selected']],
          ['b', ['exposure']],
          ['a b', ['exposure']],
        ])}
      />,
    );

    await waitFor(() => expect(created).toHaveLength(1));
    expect(canvas().decorated('selected')).toEqual(['a']);
    expect(canvas().decorated('exposure')).toEqual(['b', 'a b']);
  });

  it('changes the decorations without a new instance, and takes the old ones off', async () => {
    const { rerender } = render(
      <GraphCanvas
        elements={elements}
        label="A graph"
        decorations={decorations([['a', ['selected']]])}
      />,
    );
    await waitFor(() => expect(created).toHaveLength(1));

    rerender(
      <GraphCanvas
        elements={elements}
        label="A graph"
        decorations={decorations([
          ['b', ['selected']],
          ['a', ['impact']],
        ])}
      />,
    );

    expect(created).toHaveLength(1);
    expect(canvas().decorated('selected')).toEqual(['b']);
    expect(canvas().decorated('impact')).toEqual(['a']);
  });

  it('tells which entity was tapped, and never a box', async () => {
    const onSelect = jest.fn();
    render(<GraphCanvas elements={elements} label="A graph" onSelect={onSelect} />);
    await waitFor(() => expect(created).toHaveLength(1));

    act(() => canvas().tap('b'));
    act(() => canvas().tap('box'));

    expect(onSelect.mock.calls).toEqual([['b']]);
  });
});
