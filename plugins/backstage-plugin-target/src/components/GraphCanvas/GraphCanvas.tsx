import type { Core, ElementDefinition, StylesheetJson } from 'cytoscape';
import { useEffect, useRef } from 'react';
import { loadCytoscape } from './cytoscape';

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
  };
}

function stylesheet(colors: ReturnType<typeof themeColors>): StylesheetJson {
  return [
    {
      selector: 'node',
      style: {
        label: 'data(label)',
        color: colors.text,
        'background-color': colors.node,
        'border-color': colors.border,
        'border-width': 1,
        'font-size': 12,
        'text-wrap': 'wrap',
        'text-valign': 'bottom',
        'text-margin-y': 4,
        width: 28,
        height: 28,
      },
    },
    {
      selector: 'node.centre',
      style: {
        'background-color': colors.centre,
        'border-color': colors.centre,
        'border-width': 3,
        'font-weight': 'bold',
      },
    },
    {
      selector: 'edge',
      style: {
        width: 1.5,
        'line-color': colors.edge,
        'curve-style': 'bezier',
        // The arrow head is on the side of `target`, the entity that is required.
        'target-arrow-shape': 'triangle',
        'target-arrow-color': colors.edge,
      },
    },
  ];
}

/**
 * A Cytoscape.js canvas with a layered dagre layout. The component owns one instance: it is
 * created once the library is loaded and destroyed when the elements change or the component
 * unmounts. Labels are drawn on the canvas as text, so catalog text is never markup here.
 */
export function GraphCanvas(props: {
  elements: ElementDefinition[];
  /** What the canvas shows, for a screen reader. */
  label: string;
  height?: number;
}) {
  const { elements, label, height = 520 } = props;
  const container = useRef<HTMLDivElement>(null);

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
          rankSep: 70,
          nodeDimensionsIncludeLabels: true,
          fit: true,
          padding: 24,
          // Fitting a handful of nodes to the canvas would blow them up: never above 1:1.
          stop: ({ cy: drawn }: { cy: Core }) => {
            if (drawn.zoom() > 1) {
              drawn.zoom(1);
              drawn.center();
            }
          },
        } as cytoscape.LayoutOptions,
        minZoom: 0.2,
        maxZoom: 3,
      });
    });
    return () => {
      unmounted = true;
      cy?.destroy();
    };
  }, [elements]);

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
