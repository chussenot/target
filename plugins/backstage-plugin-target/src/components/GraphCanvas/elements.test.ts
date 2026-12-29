import cytoscape from 'cytoscape';
import dagre from 'cytoscape-dagre';
import neighborhood from '../../__testUtils__/recorded/shared-database/neighborhood-db.json';
import type { NeighborhoodResponse } from '../../api';
import { toElements } from './elements';

const { nodes, edges } = (neighborhood as NeighborhoodResponse).data;

describe('toElements', () => {
  it('gives one node per entity and one edge per declared dependency, as returned', () => {
    const elements = toElements(nodes, edges, 'resource:default/db');

    expect(elements.filter(e => e.group === 'nodes').map(e => e.data.id)).toEqual(
      nodes.map(node => node.ref),
    );
    expect(
      elements
        .filter(e => e.group === 'edges')
        .map(e => [e.data.source, e.data.class, e.data.target]),
    ).toEqual(edges.map(edge => [edge.source, edge.class, edge.target]));
  });

  it('draws every arrow from the entity that requires to the entity that is required', () => {
    const elements = toElements(nodes, edges);

    // In shared-database the four services require the database, never the reverse.
    for (const edge of elements.filter(e => e.group === 'edges')) {
      expect(edge.data.target).toBe('resource:default/db');
      expect(edge.data.source).toMatch(/^component:default\//);
    }
  });

  it('marks the centre and nothing else', () => {
    const elements = toElements(nodes, edges, 'resource:default/db');

    expect(elements.filter(e => e.classes === 'centre').map(e => e.data.id)).toEqual([
      'resource:default/db',
    ]);
  });

  it('says on a node how many of its neighbors are not shown', () => {
    const elements = toElements(nodes, edges);
    const label = (id: string) => elements.find(e => e.data.id === id)?.data.label;

    expect(label('component:default/o1')).toBe('o1\n+1 not shown');
    expect(label('resource:default/db')).toBe('db');
  });

  it('never makes an owner, a system or a domain a node or an edge', () => {
    const ids = toElements(nodes, edges).map(e => String(e.data.id));

    expect(ids.some(id => /^(group|user|system|domain):/.test(id))).toBe(false);
  });

  it('labels a node with its title as plain text', () => {
    const [first, ...rest] = nodes;
    const elements = toElements(
      [{ ...first, title: '<img src=x onerror=alert(1)>' }, ...rest],
      edges,
    );

    expect(elements[0].data.label).toBe(
      '<img src=x onerror=alert(1)>\n+1 not shown',
    );
  });

  // ADR 0006 left one thing unverified: that the pinned Cytoscape.js and its dagre layout
  // work together. Headless: no canvas is needed to lay a graph out.
  it('is laid out in layers by the pinned Cytoscape.js and dagre', () => {
    cytoscape.use(dagre);
    const cy = cytoscape({
      headless: true,
      styleEnabled: false,
      elements: toElements(nodes, edges, 'resource:default/db'),
    });
    cy.layout({ name: 'dagre', rankDir: 'TB' } as cytoscape.LayoutOptions).run();

    expect(cy.nodes()).toHaveLength(5);
    expect(cy.edges()).toHaveLength(4);
    const y = (id: string) => cy.getElementById(id).position('y');
    // What is required is drawn below what requires it.
    for (const service of ['o1', 'o2', 'p1', 's1']) {
      expect(y('resource:default/db')).toBeGreaterThan(y(`component:default/${service}`));
    }
    cy.destroy();
  });
});
