import type { Core, ElementDefinition, StylesheetJson } from 'cytoscape';
import { useEffect, useRef } from 'react';
import { loadCytoscape } from './cytoscape';
import { columnsFor, wrapWideLayers } from './layout';

/**
 * The classes a decoration may put on an element. They change how an element looks, never
 * which elements there are, so changing them does not lay the graph out again.
 *
 * - `selected`: the entity whose details are shown.
 * - `impact`: it requires the selected entity. `exposure`: the selected entity requires it.
 * - `on-path`: on the highlighted path. `subdued`: not on it, while a path is highlighted.
 */
export const DECORATIONS = ['selected', 'impact', 'exposure', 'on-path', 'subdued'] as const;
export type Decoration = (typeof DECORATIONS)[number];

/** The space a node and its wrapped label take in a folded layer. */
const CELL = { columnWidth: 150, rowHeight: 84, layerGap: 70 };
/** How far from its end an edge is labelled: the label, about 110 px long, clears the node. */
const EDGE_LABEL_OFFSET = 66;
/** A label is wrapped at this width, so that two neighbours never overlap. */
const LABEL_WIDTH = 112;

/** A canvas does not inherit CSS: the colours are read from the theme when the graph is drawn. */
function themeColors(element: HTMLElement) {
  const style = getComputedStyle(element);
  const read = (name: string, otherwise: string) =>
    style.getPropertyValue(name).trim() || otherwise;
  return {
    text: read('--bui-fg-primary', '#1f1f1f'),
    node: read('--bui-bg-neutral-3', '#e0e0e0'),
    border: read('--bui-border-2', '#8c8c8c'),
    edge: read('--bui-fg-secondary', '#6b6b6b'),
    centre: read('--bui-accent-bg', '#1f5493'),
    onCentre: '#ffffff',
    surface: read('--bui-bg-neutral-1', '#ffffff'),
    impact: read('--bui-fg-warning', '#b45309'),
    exposure: read('--bui-fg-announcement', '#1d4ed8'),
    path: read('--bui-fg-positive', '#15803d'),
  };
}

/**
 * How the graph looks. No meaning is carried by a colour alone: a kind is a shape, the two
 * sides of the selected entity are a solid and a dashed line, a box says "System" or
 * "Domain" in its label, an edge says "requires", and what an entity leaves out or is
 * excluded for is written in its label.
 */
function stylesheet(colors: ReturnType<typeof themeColors>): StylesheetJson {
  return [
    {
      // An entity is a card that holds its own label: an arrow ends at its outline and
      // never runs through its name.
      selector: 'node',
      style: {
        label: 'data(label)',
        color: colors.text,
        'background-color': colors.node,
        'border-color': colors.border,
        'border-width': 1,
        'font-size': 11,
        'text-wrap': 'wrap',
        'text-max-width': `${LABEL_WIDTH}px`,
        'text-overflow-wrap': 'anywhere',
        'text-valign': 'center',
        'text-halign': 'center',
        // Too small to read is drawn as nothing rather than as a smear.
        'min-zoomed-font-size': 6,
        shape: 'round-rectangle',
        width: 'label',
        height: 'label',
        padding: '9px',
      },
    },
    { selector: 'node[kind = "api"]', style: { shape: 'hexagon', padding: '14px' } },
    { selector: 'node[kind = "resource"]', style: { shape: 'barrel' } },
    { selector: 'node[?excludedType]', style: { 'background-opacity': 0.35 } },
    {
      selector: 'node[box]',
      style: {
        shape: 'round-rectangle',
        // A box is an outline: the arrows are drawn under it and show through, so that
        // its label, on an opaque ground, is never struck through by one.
        'background-opacity': 0,
        'border-color': colors.border,
        'border-width': 1,
        'border-style': 'solid',
        'text-valign': 'top',
        'text-halign': 'center',
        'text-margin-y': -4,
        'text-max-width': '400px',
        'text-background-color': colors.surface,
        'text-background-opacity': 1,
        'text-background-padding': '2px',
        'font-size': 11,
        'font-weight': 'bold',
        width: 'auto',
        height: 'auto',
        padding: '16px',
      },
    },
    { selector: 'node[box = "domain"]', style: { 'border-style': 'dashed' } },
    {
      selector: 'node.centre',
      style: {
        'background-color': colors.centre,
        'border-color': colors.centre,
        color: colors.onCentre,
        'font-weight': 'bold',
        'font-size': 13,
      },
    },
    {
      selector: 'edge',
      style: {
        width: 1.5,
        'z-compound-depth': 'bottom',
        'line-color': colors.edge,
        'curve-style': 'bezier',
        // The arrow head is on the side of `target`, the entity that is required.
        'target-arrow-shape': 'triangle',
        'target-arrow-color': colors.edge,
        color: colors.text,
        'font-size': 9,
        'min-zoomed-font-size': 8,
        'text-background-color': colors.surface,
        'text-background-opacity': 0.85,
        'text-background-padding': '2px',
      },
    },
    // The words of an edge, "requires" and its class, lie along it near one of its ends.
    {
      selector: 'edge[labelAt = "source"]',
      style: {
        'source-label': 'data(label)',
        'source-text-offset': EDGE_LABEL_OFFSET,
        'source-text-rotation': 'autorotate',
      },
    },
    {
      selector: 'edge[labelAt = "target"]',
      style: {
        'target-label': 'data(label)',
        'target-text-offset': EDGE_LABEL_OFFSET,
        'target-text-rotation': 'autorotate',
      },
    },
    // The two sides of the selected entity: a solid line for what requires it, a dashed
    // line for what it requires.
    {
      selector: 'node.impact',
      style: { 'border-color': colors.impact, 'border-width': 3, 'border-style': 'solid' },
    },
    {
      selector: 'node.exposure',
      style: { 'border-color': colors.exposure, 'border-width': 3, 'border-style': 'dashed' },
    },
    {
      selector: 'edge.impact',
      style: {
        'line-color': colors.impact,
        'target-arrow-color': colors.impact,
        'line-style': 'solid',
        width: 2,
      },
    },
    {
      selector: 'edge.exposure',
      style: {
        'line-color': colors.exposure,
        'target-arrow-color': colors.exposure,
        'line-style': 'dashed',
        width: 2,
      },
    },
    {
      selector: 'node.selected',
      style: {
        'overlay-color': colors.centre,
        'overlay-opacity': 0.2,
        'overlay-padding': 8,
        'font-weight': 'bold',
      },
    },
    {
      selector: 'node.on-path',
      style: { 'border-color': colors.path, 'border-width': 4, 'border-style': 'solid' },
    },
    {
      selector: 'edge.on-path',
      style: {
        'line-color': colors.path,
        'target-arrow-color': colors.path,
        'line-style': 'solid',
        width: 4,
        'z-index': 10,
      },
    },
    { selector: '.subdued', style: { opacity: 0.25 } },
  ];
}

/**
 * After dagre: fold the layers that are too wide for a picture, then show the whole graph,
 * never larger than 1:1.
 */
function arrange(cy: Core) {
  const leaves = cy.nodes(':childless');
  const aspect = cy.width() / Math.max(cy.height(), 1);
  const positions = wrapWideLayers(
    leaves.map(node => ({
      id: node.id(),
      ...node.position(),
      group: (node.data('parent') ?? node.data('system') ?? undefined) as
        | string
        | undefined,
    })),
    { columns: columnsFor(leaves.length, aspect, CELL), ...CELL },
  );
  if (positions) {
    cy.batch(() => {
      leaves.positions(node => positions.get(node.id()) ?? node.position());
    });
  }
  cy.fit(undefined, 24);
  // Fitting a handful of nodes to the canvas would blow them up: never above 1:1.
  if (cy.zoom() > 1) {
    cy.zoom(1);
    cy.center();
  }
}

/**
 * A Cytoscape.js canvas with a layered dagre layout. The component owns one instance: it is
 * created once the library is loaded and destroyed when the elements change or the component
 * unmounts. Labels are drawn on the canvas as text, so catalog text is never markup here.
 *
 * `decorations` changes how elements look without a new layout. `onSelect` is told the id of
 * a node that was tapped. A canvas cannot be read by a screen reader or reached with the
 * keyboard: whoever uses this component shows the same elements as text beside it.
 */
export function GraphCanvas(props: {
  elements: ElementDefinition[];
  /** What the canvas shows, for a screen reader. */
  label: string;
  height?: number;
  /** For each element id, the decorations it carries. An id that is absent carries none. */
  decorations?: ReadonlyMap<string, readonly Decoration[]>;
  onSelect?: (id: string) => void;
}) {
  const { elements, label, height = 520, decorations, onSelect } = props;
  const container = useRef<HTMLDivElement>(null);
  const instance = useRef<Core>();
  const current = useRef({ decorations, onSelect });
  current.current = { decorations, onSelect };

  useEffect(() => {
    let cy: Core | undefined;
    let unmounted = false;
    loadCytoscape().then(cytoscape => {
      if (unmounted || !container.current) {
        return;
      }
      cy = cytoscape({
        container: container.current,
        elements,
        style: stylesheet(themeColors(container.current)),
        // Top to bottom along the arrows: what is required is below what requires it, so
        // a failure travels up the picture.
        layout: {
          name: 'dagre',
          rankDir: 'TB',
          nodeSep: 40,
          // Room for the words of an edge between two layers.
          rankSep: 130,
          nodeDimensionsIncludeLabels: true,
          fit: true,
          padding: 24,
          stop: ({ cy: drawn }: { cy: Core }) => arrange(drawn),
        } as cytoscape.LayoutOptions,
        minZoom: 0.05,
        maxZoom: 3,
      });
      instance.current = cy;
      if (current.current.onSelect) {
        cy.on('tap', 'node', event => {
          const id = String(event.target.id());
          // A box of a system or a domain is not an entity: nothing to select.
          if (!event.target.data('box')) {
            current.current.onSelect?.(id);
          }
        });
      }
      decorate(cy, current.current.decorations);
    });
    return () => {
      unmounted = true;
      instance.current = undefined;
      cy?.destroy();
    };
  }, [elements]);

  useEffect(() => {
    if (instance.current) {
      decorate(instance.current, decorations);
    }
  }, [decorations]);

  return (
    <div
      ref={container}
      role="img"
      aria-label={label}
      data-testid="target-graph-canvas"
      style={{
        height,
        width: '100%',
        border: '1px solid var(--bui-border-1)',
        borderRadius: 'var(--bui-radius-2)',
      }}
    />
  );
}

/** Puts the decorations on the elements, and takes off those that are no longer given. */
function decorate(
  cy: Core,
  decorations: ReadonlyMap<string, readonly Decoration[]> | undefined,
) {
  if (!decorations) {
    return;
  }
  cy.batch(() => {
    cy.elements().forEach(element => {
      element.removeClass(DECORATIONS.join(' '));
      const wanted = decorations.get(element.id());
      if (wanted?.length) {
        element.addClass(wanted.join(' '));
      }
    });
  });
}
