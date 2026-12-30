// The layered layout of dagre puts every node of a rank on one line. A hub with hundreds of
// direct dependents then gives a picture tens of thousands of pixels wide and one node high,
// which no zoom makes readable. These helpers keep the layers of dagre and fold a wide layer
// into rows. They are pure: positions in, positions out.

/** A node dagre placed. `group` is the box it is drawn in, if any. */
export type Placed = { id: string; x: number; y: number; group?: string };

export type WrapOptions = {
  /** The most nodes of one row. */
  columns: number;
  /** The distance between two nodes of a row: a node and its wrapped label fit in it. */
  columnWidth: number;
  /** The distance between two rows of one layer. */
  rowHeight: number;
  /** What is added between two layers, so that a layer reads as one block. */
  layerGap: number;
};

/** Two nodes whose `y` differ by less than this are in the same layer. */
const SAME_LAYER = 12;

/**
 * The most nodes of a row for `count` nodes on a canvas `aspect` times as wide as high, so
 * that the folded picture has about the shape of the canvas. At least 6.
 */
export function columnsFor(
  count: number,
  aspect: number,
  options: Pick<WrapOptions, 'columnWidth' | 'rowHeight'>,
): number {
  const shape = (aspect > 0 ? aspect : 1) * (options.rowHeight / options.columnWidth);
  return Math.max(6, Math.ceil(Math.sqrt(Math.max(count, 1) * shape)));
}

/** The layers of a layout, top to bottom, each left to right. */
export function layers(nodes: readonly Placed[]): Placed[][] {
  const sorted = [...nodes].sort((a, b) => a.y - b.y || a.x - b.x || (a.id < b.id ? -1 : 1));
  const result: Placed[][] = [];
  let top = Number.NEGATIVE_INFINITY;
  for (const node of sorted) {
    if (node.y - top >= SAME_LAYER) {
      result.push([]);
      top = node.y;
    }
    result[result.length - 1].push(node);
  }
  return result.map(layer => [...layer].sort((a, b) => a.x - b.x || (a.id < b.id ? -1 : 1)));
}

/**
 * The positions of `nodes` with every layer of more than `columns` nodes folded into rows.
 * Nothing when no layer is that wide: the layout of dagre is kept as it is.
 *
 * The layers keep their order, so what is required stays below what requires it. Inside a
 * layer the nodes of one box stay together, and a box that fits in a row is not split over
 * two.
 */
export function wrapWideLayers(
  nodes: readonly Placed[],
  options: WrapOptions,
): Map<string, { x: number; y: number }> | undefined {
  const all = layers(nodes);
  if (!all.some(layer => layer.length > options.columns)) {
    return undefined;
  }
  const positions = new Map<string, { x: number; y: number }>();
  let y = 0;
  for (const layer of all) {
    // The nodes of one box side by side, the boxes in the order dagre gave their first node.
    const units: Placed[][] = [];
    const unitOf = new Map<string, Placed[]>();
    for (const node of layer) {
      const unit = node.group === undefined ? undefined : unitOf.get(node.group);
      if (unit) {
        unit.push(node);
      } else {
        const created = [node];
        units.push(created);
        if (node.group !== undefined) {
          unitOf.set(node.group, created);
        }
      }
    }
    const rows: Placed[][] = [[]];
    for (const unit of units) {
      let row = rows[rows.length - 1];
      if (
        row.length > 0 &&
        row.length + unit.length > options.columns &&
        unit.length <= options.columns
      ) {
        row = [];
        rows.push(row);
      }
      for (const node of unit) {
        if (row.length === options.columns) {
          row = [];
          rows.push(row);
        }
        row.push(node);
      }
    }
    for (const [index, row] of rows.entries()) {
      for (const [column, node] of row.entries()) {
        positions.set(node.id, {
          x: (column - (row.length - 1) / 2) * options.columnWidth,
          y: y + index * options.rowHeight,
        });
      }
    }
    y += rows.length * options.rowHeight + options.layerGap;
  }
  return positions;
}
