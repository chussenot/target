import { declaredOrNot, displayName, shortRef } from './entityText';

describe('entity text', () => {
  it('names an entity by its title when the catalog declares one', () => {
    expect(displayName({ name: 'db', title: 'Orders database' })).toBe(
      'Orders database',
    );
    expect(displayName({ name: 'db', title: null })).toBe('db');
    expect(displayName({ name: 'db', title: '  ' })).toBe('db');
  });

  it('says so when an attribute is not declared', () => {
    expect(declaredOrNot(null)).toBe('not declared');
    expect(shortRef(null, 'group')).toBe('not declared');
  });

  it('shortens a ref as Backstage does', () => {
    expect(shortRef('group:default/team-a', 'group')).toBe('team-a');
    expect(shortRef('user:default/jane', 'group')).toBe('user:jane');
    expect(shortRef('system:retail/orders', 'system')).toBe('retail/orders');
    expect(shortRef('not a ref', 'system')).toBe('not a ref');
  });
});
