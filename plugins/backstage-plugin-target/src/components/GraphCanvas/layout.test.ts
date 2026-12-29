import cytoscape from 'cytoscape';
import dagre from 'cytoscape-dagre';
import hub from '../../__testUtils__/recorded/generated-large/neighborhood-hub.json';
import type { NeighborhoodResponse } from '../../api';
import { toElements } from './elements';
import { columnsFor, layers, wrapWideLayers, type Placed } from './layout';

const OPTIONS = { columns: 4, columnWidth: 100, rowHeight: 80, layerGap: 40 };

const row = (y: number, count: number, group?: (index: number) => string): Placed[] =>
  Array.from({ length: count }, (_, index) => ({
    id: `n${y}-${String(index).padStart(3, '0')}`,
    x: index * 70,
    y,
    group: group?.(index),
  }));

describe('the layout of a wide layer', () => {
  it('reads the layers of a layout, top to bottom and left to right', () => {
    const read = layers([
      { id: 'c', x: 0, y: 140 },
      { id: 'b', x: 70, y: 3 },
      { id: 'a', x: 0, y: 0 },
    ]);

    expect(read.map(layer => layer.map(node => node.id))).toEqual([['a', 'b'], ['c']]);
  });

  it('leaves a layout alone when no layer is wider than a row', () => {
    expect(wrapWideLayers([...row(0, 4), ...row(140, 1)], OPTIONS)).toBeUndefined();
  });

  it('folds a wide layer into rows and keeps what is required below what requires it', () => {
    const dependents = row(0, 10);
    const hubNode = { id: 'hub', x: 300, y: 140 };

    const positions = wrapWideLayers([...dependents, hubNode], OPTIONS)!;

    // 10 nodes in rows of 4: three rows, then the hub below all of them.
    const ys = dependents.map(node => positions.get(node.id)!.y);
    expect(new Set(ys)).toEqual(new Set([0, 80, 160]));
    expect(ys.filter(y => y === 0)).toHaveLength(4);
    expect(ys.filter(y => y === 160)).toHaveLength(2);
    expect(positions.get('hub')!.y).toBeGreaterThan(Math.max(...ys));
    // No two nodes share a place, and no two of a row are closer than a column.
    const places = [...positions.values()].map(({ x, y }) => `${x} ${y}`);
    expect(new Set(places).size).toBe(places.length);
    const first = dependents.slice(0, 4).map(node => positions.get(node.id)!.x);
    expect(first).toEqual([-150, -50, 50, 150]);
  });

  it('keeps the nodes of one box together, and does not split a box that fits in a row', () => {
    // Boxes of 3, 3 and 2 nodes in rows of 4: one box per row.
    const boxed = row(0, 8, index => ['a', 'a', 'a', 'b', 'b', 'b', 'c', 'c'][index]);

    const positions = wrapWideLayers(boxed, OPTIONS)!;

    const rowsOf = (group: string) =>
      new Set(
        boxed.filter(node => node.group === group).map(node => positions.get(node.id)!.y),
      );
    expect(rowsOf('a')).toEqual(new Set([0]));
    expect(rowsOf('b')).toEqual(new Set([80]));
    expect(rowsOf('c')).toEqual(new Set([160]));
  });

  it('gives the folded picture about the shape of the canvas', () => {
    const size = { columnWidth: 130, rowHeight: 96 };

    expect(columnsFor(249, 1000 / 520, size)).toBe(19);
    expect(columnsFor(3, 2, size)).toBe(6);
    expect(columnsFor(249, 0, size)).toBeGreaterThanOrEqual(6);
  });

  // The neighbourhood of the hub of generated-large, laid out headless by the pinned
  // Cytoscape.js and dagre, then folded: 250 entities fit a picture a canvas can show.
  it('makes the truncated hub of generated-large a picture a canvas can show', () => {
    const { nodes, edges, query } = (hub as NeighborhoodResponse).data;
    cytoscape.use(dagre);
    const cy = cytoscape({
      headless: true,
      styleEnabled: false,
      elements: toElements(nodes, edges, query.ref),
    });
    cy.layout({ name: 'dagre', rankDir: 'TB' } as cytoscape.LayoutOptions).run();
    const placed = cy.nodes().map(node => ({ id: node.id(), ...node.position() }));
    const width = (xs: number[]) => Math.max(...xs) - Math.min(...xs);
    // Why the fold exists: dagre alone puts the dependents on one line.
    expect(width(placed.map(node => node.x))).toBeGreaterThan(5000);

    const size = { columnWidth: 130, rowHeight: 96, layerGap: 60 };
    const columns = columnsFor(placed.length, 1000 / 520, size);
    const positions = wrapWideLayers(placed, { columns, ...size })!;

    expect(positions.size).toBe(nodes.length);
    const xs = [...positions.values()].map(position => position.x);
    const ys = [...positions.values()].map(position => position.y);
    expect(width(xs)).toBeLessThan(columns * size.columnWidth);
    expect(width(ys)).toBeLessThan(2500);
    // The hub is required by every other node drawn: it stays below them all.
    const others = [...positions].filter(([id]) => id !== query.ref).map(([, at]) => at.y);
    expect(positions.get(query.ref)!.y).toBeGreaterThan(Math.max(...others));
    cy.destroy();
  });
});
