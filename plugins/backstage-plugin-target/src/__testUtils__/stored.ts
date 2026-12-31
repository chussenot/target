// The stored routes of the service, replayed from the recordings of one proposals directory.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import type { JsonBodyType } from 'msw';
import noDirectory from './recorded/no-directory/proposals.json';
import packageRefused from './recorded/stored/package-environment-not-allowed.json';
import packageComplete from './recorded/stored/package-complete.json';
import storedHub from './recorded/stored/proposals-hub-selector.json';
import resultsComplete from './recorded/stored/results-complete.json';
import { replay, type Seen } from './api';

/** The id of the proposal `complete` of the directory `stored`. */
export const COMPLETE = 'tgt-hub-selector-97126965a5';
/** Its YAML, as the service sends it. */
export const storedYaml = readFileSync(
  join(__dirname, 'recorded/stored/proposal-complete.yaml.txt'),
  'utf8',
);

/** A service without a proposals directory: what the tests of a draft are read against. */
export const withoutDirectory = () => replay('/proposals', noDirectory);

type Answer = JsonBodyType | ((url: URL) => Response | JsonBodyType);

/** The service reading `stored`, with `kind-test` allowed. Any answer can be another one. */
export function storedService(
  answers: { proposals?: Answer; results?: Answer; package?: Answer } = {},
  seen: Seen[] = [],
) {
  return [
    replay('/proposals', answers.proposals ?? storedHub, seen),
    replay('/results', answers.results ?? resultsComplete, seen),
    replay('/proposal/package', answers.package ?? packageComplete, seen),
  ];
}

export { packageComplete, packageRefused, resultsComplete, storedHub };
