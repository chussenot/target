import cytoscape from 'cytoscape';
import dagre from 'cytoscape-dagre';
import neighborhood from '../../__testUtils__/recorded/shared-database/neighborhood-db.json';
import type { NeighborhoodResponse } from '../../api';
import { BOX_LIMIT, boxesDrawn, toElements } from './elements';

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

  it('says "requires" and the class on every edge', () => {
    const labels = toElements(nodes, edges)
      .filter(e => e.group === 'edges')
      .map(e => e.data.label);

    expect(new Set(labels)).toEqual(new Set(['requires (infrastructure)']));
  });

  it('labels an edge at the end where fewer arrows meet', () => {
    // Four entities require db: each edge is labelled near its own source.
    const at = toElements(nodes, edges)
      .filter(e => e.group === 'edges')
      .map(e => e.data.labelAt);
    expect(new Set(at)).toEqual(new Set(['source']));

    // One entity requires two: each edge is labelled near its own target.
    const fanOut = toElements(
      [],
      [
        { id: 'a technical b', source: 'a', target: 'b', class: 'technical' },
        { id: 'a technical c', source: 'a', target: 'c', class: 'technical' },
      ],
    );
    expect(fanOut.map(e => e.data.labelAt)).toEqual(['target', 'target']);
  });

  it('marks an entity of an excluded type in its label, not by a colour alone', () => {
    const [first, ...rest] = nodes;
    const elements = toElements([{ ...first, excludedType: true }, ...rest], edges);

    expect(elements[0].data.label).toBe(`${first.name}\n(excluded type)\n+1 not shown`);
    expect(elements[0].data.excludedType).toBe(true);
  });

  // Spec topology-visualization, "Compound nodes with grouping toggle".
  describe('grouping', () => {
    const grouped = toElements(nodes, edges, 'resource:default/db', { grouped: true });
    const flat = toElements(nodes, edges, 'resource:default/db');
    const boxes = grouped.filter(e => e.data.box);
    const entities = (elements: typeof grouped) =>
      elements.filter(e => e.group === 'nodes' && !e.data.box);

    it('Grouped by system', () => {
      // The entities of each system are drawn inside a box labelled with the system name.
      expect(
        boxes.filter(e => e.data.box === 'system').map(e => e.data.label),
      ).toEqual(['System data', 'System orders', 'System payments', 'System shipping']);
      const boxOf = (id: string) =>
        grouped.find(e => e.data.id === id)?.data.parent as string;
      expect(boxOf('component:default/o1')).toBe('system box system:default/orders');
      expect(boxOf('component:default/o2')).toBe('system box system:default/orders');
      expect(boxOf('component:default/p1')).toBe('system box system:default/payments');
      // The domain the systems declare is a box around their boxes.
      expect(boxes.filter(e => e.data.box === 'domain').map(e => e.data.label)).toEqual([
        'Domain retail',
      ]);
      expect(boxOf('system box system:default/orders')).toBe(
        'domain box domain:default/retail',
      );
    });

    it('Toggle off', () => {
      // The same entity nodes and the same edges, without enclosing boxes.
      expect(flat.filter(e => e.data.box)).toEqual([]);
      expect(entities(flat).map(e => e.data.id)).toEqual(
        entities(grouped).map(e => e.data.id),
      );
      expect(entities(flat).some(e => 'parent' in e.data)).toBe(false);
      expect(flat.filter(e => e.group === 'edges')).toEqual(
        grouped.filter(e => e.group === 'edges'),
      );
    });

    it('never makes a box the end of an edge, and adds or redirects none', () => {
      const boxIds = new Set(boxes.map(e => e.data.id));
      const drawn = grouped.filter(e => e.group === 'edges');

      expect(drawn.map(e => [e.data.source, e.data.class, e.data.target])).toEqual(
        edges.map(edge => [edge.source, edge.class, edge.target]),
      );
      for (const edge of drawn) {
        expect(boxIds.has(edge.data.source)).toBe(false);
        expect(boxIds.has(edge.data.target)).toBe(false);
      }
    });

    it('draws no box for an owner, and none for an entity that declares no system', () => {
      const [first, ...rest] = nodes;
      const elements = toElements([{ ...first, system: null, domain: null }, ...rest], edges, undefined, {
        grouped: true,
      });

      expect(elements.find(e => e.data.id === first.ref)?.data.parent).toBeUndefined();
      expect(
        elements.some(e => /group:|team/.test(String(e.data.id))),
      ).toBe(false);
    });

    it('draws no box around more entities than a picture keeps apart', () => {
      const many = Array.from({ length: BOX_LIMIT + 1 }, (_, index) => ({
        ...nodes[0],
        ref: `component:default/n${index}`,
        name: `n${index}`,
      }));

      expect(boxesDrawn(true, BOX_LIMIT)).toBe(true);
      expect(boxesDrawn(true, BOX_LIMIT + 1)).toBe(false);
      expect(boxesDrawn(false, 1)).toBe(false);
      const elements = toElements(many, [], undefined, { grouped: true });
      expect(elements.filter(e => e.data.box)).toEqual([]);
      expect(elements.some(e => 'parent' in e.data)).toBe(false);
      // The system stays an attribute of each entity, for the layout and nothing else.
      expect(elements[0].data.system).toBe(nodes[0].system);
    });

    it('is laid out by the pinned Cytoscape.js and dagre with its boxes', () => {
      cytoscape.use(dagre);
      const cy = cytoscape({ headless: true, styleEnabled: false, elements: grouped });
      cy.layout({ name: 'dagre', rankDir: 'TB' } as cytoscape.LayoutOptions).run();

      expect(cy.nodes(':parent')).toHaveLength(5);
      expect(cy.nodes(':childless')).toHaveLength(5);
      expect(cy.edges()).toHaveLength(4);
      cy.destroy();
    });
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
