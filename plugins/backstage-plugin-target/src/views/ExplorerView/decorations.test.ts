import chainPath from '../../__testUtils__/recorded/linear-chain/path-a-d.json';
import noPath from '../../__testUtils__/recorded/disconnected/path-a1-b2.json';
import multiPathAnswer from '../../__testUtils__/recorded/multi-path/path-s-t.json';
import multiPath from '../../__testUtils__/recorded/multi-path/neighborhood-s.json';
import o1 from '../../__testUtils__/recorded/shared-database/neighborhood-o1.json';
import type { NeighborhoodResponse, PathResponse } from '../../api';
import { addNeighborhood, addPath, EMPTY_CANVAS, sides } from './canvas';
import { decorationsOf } from './decorations';

const data = (answer: unknown) => (answer as NeighborhoodResponse).data;
const path = (answer: unknown) => (answer as PathResponse).data;
const carrying = (decorations: Map<string, string[]>, name: string) =>
  [...decorations].filter(([, names]) => names.includes(name)).map(([id]) => id);

describe('the decorations of the canvas', () => {
  it('marks the selected entity and its two sides, nodes and edges alike', () => {
    const canvas = addNeighborhood(EMPTY_CANVAS, data(o1));
    const decorations = decorationsOf(
      canvas,
      sides(canvas, 'component:default/o1'),
      undefined,
    );

    expect(carrying(decorations, 'selected')).toEqual(['component:default/o1']);
    expect(carrying(decorations, 'impact')).toEqual([
      'component:default/w',
      'component:default/w technical component:default/o1',
    ]);
    expect(carrying(decorations, 'exposure')).toEqual([
      'resource:default/db',
      'component:default/o1 infrastructure resource:default/db',
    ]);
    expect(carrying(decorations, 'subdued')).toEqual([]);
  });

  // Spec topology-visualization, "Path highlighting".
  it('Path along the chain', () => {
    const canvas = addPath(EMPTY_CANVAS, path(chainPath));
    const decorations = decorationsOf(
      canvas,
      sides(canvas, 'component:default/a'),
      path(chainPath),
    );

    // Every node and edge of the chain is highlighted.
    expect(carrying(decorations, 'on-path')).toHaveLength(7);
    expect(carrying(decorations, 'subdued')).toEqual([]);
  });

  it('One path shown among several', () => {
    const canvas = addNeighborhood(EMPTY_CANVAS, data(multiPath));
    const decorations = decorationsOf(
      canvas,
      sides(canvas, 'component:default/s'),
      path(multiPathAnswer),
    );

    // Exactly the path of the API: s, t and the edge between them. The rest is subdued.
    expect(carrying(decorations, 'on-path')).toEqual([
      'component:default/s',
      'component:default/t',
      'component:default/s technical component:default/t',
    ]);
    expect(carrying(decorations, 'subdued')).toEqual([
      'component:default/m',
      'component:default/p',
      'component:default/m technical component:default/t',
      'component:default/s technical component:default/m',
      'component:default/s technical component:default/p',
    ]);
    // One reading at a time: the two sides are not drawn over a path.
    expect(carrying(decorations, 'impact')).toEqual([]);
    expect(carrying(decorations, 'exposure')).toEqual([]);
  });

  it('No path between islands', () => {
    const canvas = addNeighborhood(EMPTY_CANVAS, data(multiPath));
    const decorations = decorationsOf(
      canvas,
      sides(canvas, 'component:default/s'),
      path(noPath),
    );

    expect(carrying(decorations, 'on-path')).toEqual([]);
    expect(carrying(decorations, 'subdued')).toEqual([]);
  });
});
