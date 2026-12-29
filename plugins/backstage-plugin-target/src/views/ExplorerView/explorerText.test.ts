import targets from '../../__testUtils__/recorded/shared-database/targets.json';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { BOX_LIMIT } from '../../components/GraphCanvas';
import {
  ALL_CLASSES,
  CLASSES,
  DIRECTIONS,
  hiddenText,
  LABEL_TEXT,
  LEGEND,
  partialText,
  sidesSummary,
  sideText,
} from './explorerText';

// The contract, read where it is committed: outside this package.
const openapi = JSON.parse(
  readFileSync(join(__dirname, '../../../../../openapi/target.openapi.json'), 'utf8'),
);
const parameter = (name: string) =>
  openapi.paths['/api/v1/graph/neighborhood'].get.parameters.find(
    (candidate: { name: string }) => candidate.name === name,
  ).schema;

describe('the words of the explorer', () => {
  it('offers the dependency classes and the directions of the API, all of them', () => {
    expect(ALL_CLASSES).toEqual(parameter('classes').items.enum);
    expect(CLASSES.map(({ label }) => label)).toEqual([
      'Technical',
      'Infrastructure',
      'API consumption',
      'API provision',
    ]);
    expect([...DIRECTIONS.map(({ id }) => id)].sort()).toEqual(
      [...openapi.components.schemas.Direction.enum].sort(),
    );
    // Ownership and containment are never offered as something to draw.
    expect(ALL_CLASSES).not.toContain('ownership');
    expect(ALL_CLASSES).not.toContain('containment');
  });

  it('writes the labels as the API does', () => {
    expect(LABEL_TEXT).toEqual(
      Object.fromEntries(
        targets.data.labelCounts.map(({ id, displayText }) => [id, displayText]),
      ),
    );
    expect(Object.keys(LABEL_TEXT).sort()).toEqual(
      [...openapi.components.schemas.LabelId.enum].sort(),
    );
  });

  it('says every direction and every side with "requires"', () => {
    for (const { label } of DIRECTIONS) {
      expect(label).toMatch(/requires/);
    }
    expect(sideText('impact', 'db')).toBe('requires db (impact side)');
    expect(sideText('exposure', 'db')).toBe('required by db (exposure side)');
    expect(sideText('both', 'db')).toMatch(/requires db and is required by it/);
    expect(sideText('none', 'db')).toBe('no chain of the edges drawn joins it');
    expect(sideText('selected', 'db')).toBe('selected');
  });

  it('tells impact from exposure in words, and counts nothing', () => {
    const summary = sidesSummary('db');

    expect(summary.impact).toBe(
      'Impact side, solid outline: the entities drawn that require db, directly or through chains of the edges drawn.',
    );
    expect(summary.exposure).toBe(
      'Exposure side, dashed outline: the entities drawn that db requires, directly or through chains of the edges drawn.',
    );
    expect(summary.caveat).toMatch(
      /the blast radius of an entity, an upper bound over declared dependencies, is in its dossier/,
    );
    expect(Object.values(summary).join(' ')).not.toMatch(/\d/);
  });

  it('says what is not shown with its count, never as a silent cut', () => {
    expect(hiddenText(3)).toBe('3 more not shown');
    expect(hiddenText(0)).toBe('none');
    expect(hiddenText(undefined)).toBe('not read yet');
    const sentences = partialText({
      nodesWithHidden: 246,
      unread: 2,
      hiddenEdges: 11,
    });
    expect(sentences.join(' ')).toMatch(
      /246 of the entities drawn have neighbors that are not shown: each says how many/,
    );
    expect(sentences.join(' ')).toMatch(/edges between the entities drawn: 11 more not shown/);
    expect(sentences.join(' ')).toMatch(/2 of the entities drawn were added by a path/);
    expect(
      partialText({ nodesWithHidden: 1, unread: 0, hiddenEdges: 0 }).join(' '),
    ).not.toMatch(/edges between/);
  });

  it('has a legend that says what an arrow means and that ownership is no arrow', () => {
    const text = LEGEND.map(({ sign, meaning }) => `${sign}: ${meaning}`).join('\n');

    expect(text).toMatch(
      /An arrow goes from the entity that requires to the entity that is required: A requires B/,
    );
    expect(text).toMatch(/Impact side: the entities that require the selected entity/);
    expect(text).toMatch(/Exposure side: the entities the selected entity requires/);
    expect(text).toMatch(/Containment and ownership are attributes: neither is ever an arrow/);
    expect(text).toMatch(/excluded type/);
    expect(text).toContain(`up to ${BOX_LIMIT} entities`);
  });
});
