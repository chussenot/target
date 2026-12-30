import chainPath from '../../__testUtils__/recorded/linear-chain/path-a-d.json';
import chainCDependents from '../../__testUtils__/recorded/linear-chain/neighborhood-c-dependents.json';
import chainA from '../../__testUtils__/recorded/linear-chain/neighborhood-a.json';
import noPath from '../../__testUtils__/recorded/disconnected/path-a1-b2.json';
import largeHub from '../../__testUtils__/recorded/generated-large/neighborhood-hub.json';
import multiPath from '../../__testUtils__/recorded/multi-path/neighborhood-s.json';
import o1 from '../../__testUtils__/recorded/shared-database/neighborhood-o1.json';
import starHub from '../../__testUtils__/recorded/star/neighborhood-h.json';
import starLeaf from '../../__testUtils__/recorded/star/neighborhood-s1.json';
import type { NeighborhoodResponse, PathResponse } from '../../api';
import {
  addNeighborhood,
  addPath,
  edgeSide,
  elementCount,
  EMPTY_CANVAS,
  partial,
  pathElements,
  sides,
} from './canvas';

const data = (answer: unknown) => (answer as NeighborhoodResponse).data;
const path = (answer: unknown) => (answer as PathResponse).data;
const refs = (canvas: { nodes: readonly { ref: string }[] }) =>
  canvas.nodes.map(node => node.ref);

describe('the canvas of the explorer', () => {
  it('holds a neighborhood as the API returned it, nothing more', () => {
    const canvas = addNeighborhood(EMPTY_CANVAS, data(starLeaf));

    expect(refs(canvas)).toEqual(['component:default/s1', 'resource:default/h']);
    expect(canvas.edges.map(edge => edge.id)).toEqual([
      'component:default/s1 infrastructure resource:default/h',
    ]);
    expect(canvas.nodes[1].record).toEqual(data(starLeaf).nodes[1]);
    expect(canvas.nodes.map(node => node.hiddenNeighbors)).toEqual([0, 4]);
  });

  // Spec topology-visualization, "Neighborhood expansion with truncation shown".
  it('Expanding a leaf of the star', () => {
    const leaf = addNeighborhood(EMPTY_CANVAS, data(starLeaf));
    expect(partial(leaf)).toEqual({
      nodesWithHidden: 1,
      unread: 0,
      hiddenEdges: 0,
    });

    const expanded = addNeighborhood(leaf, data(starHub));

    // The other leaves are added; the original leaf and the hub remain.
    expect(refs(expanded)).toEqual([
      'component:default/s1',
      'component:default/s2',
      'component:default/s3',
      'component:default/s4',
      'component:default/s5',
      'resource:default/h',
    ]);
    expect(expanded.edges).toHaveLength(5);
    // The hub said 4 neighbours were not shown, then, expanded, none: the least count holds.
    expect(expanded.nodes.find(node => node.ref === 'resource:default/h')?.hiddenNeighbors).toBe(0);
    expect(partial(expanded)).toBeUndefined();
  });

  it('adds the same answer twice without drawing anything twice', () => {
    const once = addNeighborhood(EMPTY_CANVAS, data(starHub));
    const twice = addNeighborhood(once, data(starHub));

    expect(twice.nodes).toEqual(once.nodes);
    expect(twice.edges).toEqual(once.edges);
    expect(partial(twice)).toEqual(partial(once));
  });

  it('counts what an answer cut once, however often the answer is added', () => {
    const once = addNeighborhood(EMPTY_CANVAS, data(largeHub));
    const twice = addNeighborhood(once, data(largeHub));

    expect(partial(twice)?.hiddenEdges).toBe(data(largeHub).hiddenEdges);
  });

  it('does not call partial what no answer marked as truncated', () => {
    const answer = { ...data(starLeaf), truncated: false, truncatedBy: [] };

    expect(partial(addNeighborhood(EMPTY_CANVAS, answer))).toBeUndefined();
  });

  it('says that the entities a path added were not read', () => {
    const canvas = addPath(addNeighborhood(EMPTY_CANVAS, data(starHub)), path(chainPath));

    expect(partial(canvas)).toEqual({ nodesWithHidden: 0, unread: 4, hiddenEdges: 0 });
  });

  it('Truncated hub', () => {
    const canvas = addNeighborhood(EMPTY_CANVAS, data(largeHub));

    expect(data(largeHub).truncated).toBe(true);
    expect(elementCount(canvas)).toBeLessThanOrEqual(500);
    expect(elementCount(canvas)).toBe(500);
    const left = partial(canvas)!;
    expect(left.hiddenEdges).toBe(data(largeHub).hiddenEdges);
    expect(left.nodesWithHidden).toBe(
      data(largeHub).nodes.filter(node => node.hiddenNeighbors > 0).length,
    );
    expect(left.nodesWithHidden).toBeGreaterThan(200);
  });

  describe('the two sides of the selected entity', () => {
    const canvas = addNeighborhood(EMPTY_CANVAS, data(o1));

    it('tells what requires it from what it requires, along the arrows', () => {
      // w requires o1, and o1 requires db.
      const of = sides(canvas, 'component:default/o1');

      expect(Object.fromEntries(of)).toEqual({
        'component:default/o1': 'selected',
        'component:default/w': 'impact',
        'resource:default/db': 'exposure',
      });
    });

    it('follows chains of drawn edges, never against an arrow', () => {
      const of = sides(canvas, 'resource:default/db');

      // Both o1 and, through o1, w require db; db requires nothing.
      expect(of.get('component:default/o1')).toBe('impact');
      expect(of.get('component:default/w')).toBe('impact');
      expect([...of.values()]).not.toContain('exposure');
    });

    it('says so when no chain of drawn edges joins two entities', () => {
      // m and p are both required by s; neither requires the other.
      const of = sides(addNeighborhood(EMPTY_CANVAS, data(multiPath)), 'component:default/p');

      expect(of.get('component:default/s')).toBe('impact');
      expect(of.get('component:default/m')).toBe('none');
    });

    it('gives an edge the side of its ends', () => {
      const of = sides(canvas, 'component:default/o1');
      const edge = (id: string) => canvas.edges.find(candidate => candidate.id === id)!;

      expect(edgeSide(edge('component:default/w technical component:default/o1'), of)).toBe(
        'impact',
      );
      expect(
        edgeSide(edge('component:default/o1 infrastructure resource:default/db'), of),
      ).toBe('exposure');
    });

    it('sorts nothing when nothing drawn is selected', () => {
      expect(sides(canvas, undefined).size).toBe(0);
      expect(sides(canvas, 'component:default/nope').size).toBe(0);
    });
  });

  describe('a path', () => {
    // Spec topology-visualization, "Path highlighting": its elements are added when absent.
    it('Path along the chain', () => {
      const canvas = addNeighborhood(EMPTY_CANVAS, data(chainA));
      expect(refs(canvas)).toEqual(['component:default/a', 'component:default/b']);

      const withPath = addPath(canvas, path(chainPath));

      expect(refs(withPath)).toEqual([
        'component:default/a',
        'component:default/b',
        'component:default/c',
        'component:default/d',
      ]);
      expect(withPath.edges.map(edge => [edge.source, edge.class, edge.target])).toEqual([
        ['component:default/a', 'technical', 'component:default/b'],
        ['component:default/b', 'technical', 'component:default/c'],
        ['component:default/c', 'technical', 'component:default/d'],
      ]);
      // What the path answer does not say is not made up.
      const c = withPath.nodes.find(node => node.ref === 'component:default/c')!;
      expect(c).toMatchObject({ kind: 'component', name: 'c', system: null });
      expect(c.record).toBeUndefined();
      expect(c.hiddenNeighbors).toBeUndefined();
      // The record of a node that was drawn is kept.
      expect(withPath.nodes[0].record).toEqual(canvas.nodes[0].record);
      const on = pathElements(path(chainPath));
      expect([...on.nodes]).toEqual(refs(withPath));
      expect([...on.edges]).toEqual(withPath.edges.map(edge => edge.id));
    });

    it('takes a neighbor that a path drew off the count of what is not shown', () => {
      // b says one neighbor is not shown: it is c, which the path then draws.
      const canvas = addNeighborhood(EMPTY_CANVAS, data(chainA));
      const b = (of: typeof canvas) => of.nodes.find(node => node.ref === 'component:default/b');
      expect(b(canvas)?.hiddenNeighbors).toBe(1);

      const withPath = addPath(canvas, path(chainPath));

      expect(b(withPath)?.hiddenNeighbors).toBe(0);
      // The count of the API is kept beside it, and adding the path twice changes nothing.
      expect(b(withPath)?.basis?.count).toBe(1);
      expect(b(addPath(withPath, path(chainPath)))?.hiddenNeighbors).toBe(0);
    });

    it('takes nothing off a count for an edge the count did not cover', () => {
      // c was asked for its dependents only: d, which c requires, was never in its count.
      const asked = addNeighborhood(EMPTY_CANVAS, data(chainCDependents));
      const c = (of: typeof asked) => of.nodes.find(node => node.ref === 'component:default/c');
      const b = (of: typeof asked) => of.nodes.find(node => node.ref === 'component:default/b');
      const before = [b(asked)?.hiddenNeighbors, c(asked)?.hiddenNeighbors];

      const withPath = addPath(asked, path(chainPath));

      // a requires b: a dependent of b, counted, now drawn. d is no dependent of c.
      expect(before).toEqual([1, 0]);
      expect(b(withPath)?.hiddenNeighbors).toBe(0);
      expect(c(withPath)?.hiddenNeighbors).toBe(0);
    });

    it('No path between islands', () => {
      const canvas = addNeighborhood(EMPTY_CANVAS, data(chainA));

      expect(addPath(canvas, path(noPath))).toBe(canvas);
      expect(pathElements(path(noPath)).nodes.size).toBe(0);
      expect(pathElements(undefined).edges.size).toBe(0);
    });

    it('reads the record of a path node once an expansion returns it', () => {
      const withPath = addPath(EMPTY_CANVAS, path(chainPath));
      const expanded = addNeighborhood(withPath, data(chainA));

      const a = expanded.nodes.find(node => node.ref === 'component:default/a')!;
      expect(a.record?.owner).toBe('group:default/team-linear-chain');
      expect(a.hiddenNeighbors).toBe(0);
    });
  });
});
