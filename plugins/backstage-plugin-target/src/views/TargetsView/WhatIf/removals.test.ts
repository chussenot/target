import {
  addRemoval,
  dropRemoval,
  MAX_REMOVALS,
  removalCount,
  removalsOf,
  whatIfQuery,
} from './removals';

const target = 'component:default/l1';

describe('the removals of a what-if', () => {
  it('start with the selected target, which cannot be taken out', () => {
    const removals = removalsOf(target);

    expect(removals).toEqual({ target, nodes: [], edges: [] });
    expect(removalCount(removals)).toBe(1);
    expect(dropRemoval(removals, 'node', target)).toEqual(removals);
  });

  it('add an entity or an edge once, trimmed, and say why they refuse one', () => {
    let removals = removalsOf(target);
    const add = (kind: 'node' | 'edge', value: string) => {
      const result = addRemoval(removals, kind, value);
      if ('removals' in result) {
        removals = result.removals;
        return undefined;
      }
      return result.refused;
    };

    expect(add('node', '  component:default/r3 ')).toBeUndefined();
    expect(add('edge', 'component:default/r4 technical component:default/r5')).toBeUndefined();
    expect(removals.nodes).toEqual(['component:default/r3']);
    expect(removals.edges).toEqual(['component:default/r4 technical component:default/r5']);

    expect(add('node', '   ')).toBe('Enter an entity ref, such as component:default/name.');
    expect(add('edge', '')).toBe(
      'Enter an edge id, as the dossier writes it: source, class, target.',
    );
    expect(add('node', 'component:default/r3')).toBe('Already in the removals.');
    expect(add('node', target)).toBe('Already in the removals.');
    expect(removalCount(removals)).toBe(3);

    removals = dropRemoval(removals, 'node', 'component:default/r3');
    expect(removals.nodes).toEqual([]);
  });

  // Spec topology-visualization, "What-if from the selected target", scenario "Removal limit".
  it('Removal limit', () => {
    let removals = removalsOf(target);
    for (let n = 1; n < MAX_REMOVALS; n++) {
      const result = addRemoval(removals, n % 2 ? 'node' : 'edge', `component:default/n${n}`);
      expect('removals' in result).toBe(true);
      removals = 'removals' in result ? result.removals : removals;
    }
    expect(MAX_REMOVALS).toBe(50);
    expect(removalCount(removals)).toBe(50);

    expect(addRemoval(removals, 'node', 'component:default/one-more')).toEqual({
      refused:
        'A what-if takes at most 50 removals, entities and edges together: this one was not added.',
    });
    expect(addRemoval(removals, 'edge', 'a technical b')).toEqual({
      refused:
        'A what-if takes at most 50 removals, entities and edges together: this one was not added.',
    });
  });

  it('become the parameters of the request, on the snapshot of the view', () => {
    const removals = {
      target,
      nodes: ['component:default/r3'],
      edges: ['component:default/r4 technical component:default/r5'],
    };

    expect(whatIfQuery(removals, 'abc')).toEqual({
      remove: [target, 'component:default/r3'],
      removeEdge: ['component:default/r4 technical component:default/r5'],
      snapshot: 'abc',
    });
  });
});
