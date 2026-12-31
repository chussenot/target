import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { referenceOfTheTools } from './__testUtils__/reference';

const PAGE = resolve(__dirname, '../../../docs/reference/agent-tools.md');
const BEGIN = '<!-- begin: written from the registered actions, by `yarn reference` in plugins/backstage-plugin-target-backend -->';
const END = '<!-- end -->';

// The parameters, defaults, bounds and errors of the page are those of the code, or this fails.
describe('docs/reference/agent-tools.md', () => {
  it('is the page of the registered actions', async () => {
    const page = readFileSync(PAGE, 'utf8');
    const [before, rest] = page.split(BEGIN);
    const after = rest?.split(END)[1];
    expect(after).toBeDefined();
    const written = `${before}${BEGIN}\n\n${await referenceOfTheTools()}\n\n${END}${after}`;

    if (process.env.TARGET_UPDATE_REFERENCE) {
      writeFileSync(PAGE, written);
      return;
    }

    // Stale: run `yarn reference` in this package, and read the difference.
    expect(page).toBe(written);
  });
});
