import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { DIMENSIONS, nextSort, parseSort } from './columns';

// The contract, read where it is committed: outside this package.
const openapi = JSON.parse(
  readFileSync(
    join(__dirname, '../../../../../openapi/target.openapi.json'),
    'utf8',
  ),
);

describe('the ranking dimensions', () => {
  it('are the dimensions of the API, all of them, in its order', () => {
    expect(DIMENSIONS.map(d => d.dimension)).toEqual(
      openapi.components.schemas.Dimension.enum,
    );
  });

  it('read a sort parameter', () => {
    expect(parseSort('-blast-radius')).toEqual({
      dimension: 'blast-radius',
      descending: true,
    });
    expect(parseSort('depth-above')).toEqual({
      dimension: 'depth-above',
      descending: false,
    });
  });

  it('start a newly selected dimension with its greatest value, then reverse', () => {
    expect(nextSort('-blast-radius', 'fan-in')).toBe('-fan-in');
    expect(nextSort('-fan-in', 'fan-in')).toBe('fan-in');
    expect(nextSort('fan-in', 'fan-in')).toBe('-fan-in');
    expect(nextSort('fan-in', 'exposure')).toBe('-exposure');
  });

  it('leave the order alone for a column that is not a dimension', () => {
    expect(nextSort('-fan-in', 'name')).toBe('-fan-in');
  });
});
