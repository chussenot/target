import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';
import { UPPER_BOUND } from './wording';

// Spec topology-visualization, "Wording rules visible in the interface" and "API text never
// rendered as HTML". The whole source of the plugin is searched, comments included, so a
// string cannot hide from the search by how it is built. Left out: the tests, their support
// in __testUtils__/ with the recorded answers of the service, and the types generated from the
// OpenAPI document, none of which is text of the interface.
const SRC = __dirname;

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap(name => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) {
      return ['generated', '__testUtils__'].includes(name) ? [] : sources(path);
    }
    return /\.tsx?$/.test(name) && !/\.test\.tsx?$/.test(name) ? [path] : [];
  });
}

const files = sources(SRC).map(path => ({
  name: relative(SRC, path),
  text: readFileSync(path, 'utf8'),
}));

function occurrences(pattern: RegExp): string[] {
  return files.flatMap(({ name, text }) =>
    text
      .split('\n')
      .map((line, index) => ({ line, index }))
      .filter(({ line }) => pattern.test(line))
      .map(({ line, index }) => `${name}:${index + 1}: ${line.trim()}`),
  );
}

describe('the static text of the plugin', () => {
  it('is searched in every source file', () => {
    expect(files.map(file => file.name)).toEqual(
      expect.arrayContaining(['plugin.tsx', 'api/TargetClient.ts']),
    );
    expect(files.length).toBeGreaterThan(10);
  });

  it('Forbidden words absent', () => {
    expect(occurrences(/redundan/i)).toEqual([]);
    expect(occurrences(/alternative\s+(path|route)/i)).toEqual([]);
    expect(occurrences(/fall-?\s?back/i)).toEqual([]);
    // Spec "Experiment wording in the interface", scenario "Static text": what a result never
    // does, and what TARGET never records.
    expect(occurrences(/\b(proves|proof|confirms|disproves|approved)\b/i)).toEqual([]);
    // "SPOF" only ever as "Potential SPOF".
    expect(occurrences(/(?<!Potential )SPOF/)).toEqual([]);
  });

  it('never turns a string into markup', () => {
    expect(
      occurrences(
        /dangerouslySetInnerHTML|innerHTML|outerHTML|insertAdjacentHTML|document\.write|DOMParser/,
      ),
    ).toEqual([]);
  });

  it('writes the upper bound in every file that names a blast radius', () => {
    expect(UPPER_BOUND).toBe('upper bound over declared dependencies');
    const unqualified = files
      .filter(({ text }) => /blast radius/i.test(text))
      .filter(({ text }) => !text.includes(UPPER_BOUND) && !text.includes('UPPER_BOUND'))
      .map(({ name }) => name);
    expect(unqualified).toEqual([]);
  });

  it('never calls the service by its own address', () => {
    // The one address in the source: the documentation, for a link and never for a request.
    expect(occurrences(/https?:\/\/(?!backstage\.io)/)).toEqual([
      "documentation.ts:6: export const COMPLETE_A_DRAFT_URL = 'https://chussenot.github.io/target/how-to/complete-a-draft-and-store-it/';",
    ]);
    expect(
      occurrences(/COMPLETE_A_DRAFT_URL/).filter(line => !/: (import|export) /.test(line)),
    ).toEqual([expect.stringMatching(/DraftYaml\.tsx:\d+: <Link href=/)]);
    expect(occurrences(/TARGET_API_TOKEN|Bearer /)).toEqual([]);
  });
});
