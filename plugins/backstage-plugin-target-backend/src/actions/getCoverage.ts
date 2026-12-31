import { listLimit, snapshot } from './parameters';
import { CUT, DECLARED, shortened } from './readingRules';
import { cutLists } from './reduction';
import {
  registerReadAction,
  type ReadActionServices,
} from './registerReadAction';

export function registerGetCoverage(services: ReadActionServices): void {
  registerReadAction(services, {
    name: 'get-coverage',
    title: 'Coverage of the catalog',
    description: [
      'Answers how completely the software catalog declares its entities and their dependencies, and what the analysis leaves out. Read it before concluding anything from the absence of a dependency.',
      'Returns in `data`: `entities`, counted by kind and by type; `dependencyEdges`, the components and resources with and without a declared dependency; `apis`, those without provider or consumer and the definitions that could not be used; `relations`; `findings`, what was wrong in what the catalog declares; `attributes`, the entities without owner or system; `typeFilter`, the excluded component types with their entities; and `breakdown`, the same measures by owner and by system.',
      'Does not say that a declaration is right, nor what runs. A low share means that the graph is incomplete, not that few dependencies exist. It is not a grade of a team.',
      DECLARED,
      `Each list is shortened to \`listLimit\` items, the first in the order of the report, which is not an order of importance. ${shortened('listLimit')} ${CUT}`,
      'Use `get-snapshot` for which snapshot this is and how recent, and `get-dossier` for one entity.',
    ].join('\n\n'),
    parameters: z =>
      z.object({ listLimit: listLimit(z), snapshot: snapshot(z) }),
    route: '/api/v1/coverage',
    query: input => ({ snapshot: input.snapshot }),
    limitedBy: 'listLimit',
    // The route gives every list of `data` whole.
    reduce: (answer, limit, cut) => ({
      ...answer,
      data: cutLists(answer.data, limit, 'data', cut),
    }),
    command: 'target coverage --format json',
  });
}
