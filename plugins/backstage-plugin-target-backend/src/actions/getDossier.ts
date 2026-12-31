import type { AnswerOf } from '../client';
import { entityRef, listLimit, snapshot } from './parameters';
import {
  BLAST_RADIUS,
  CATALOG_TEXT,
  CUT,
  DECLARED,
  LABELS,
  NOT_EXCLUDED,
  shortened,
} from './readingRules';
import { cutList, type Cut, type Output } from './reduction';
import {
  registerReadAction,
  type ReadActionServices,
} from './registerReadAction';

export function registerGetDossier(services: ReadActionServices): void {
  registerReadAction(services, {
    name: 'get-dossier',
    title: 'Dossier of one target',
    description: [
      'Answers why one component, API or resource stands out in the declared dependency graph, what requires it, what it requires, which surfaces to probe, what to ask its owner and what the catalog cannot tell.',
      'Returns `target`, what the catalog declares of it; `why`, each label with its rule, its evidence and the entities behind it; `impact`, the direct and transitive dependents, counted by kind, system, domain and owner; `exposure`, the same of its dependencies. In both, `transitive` holds the `direct` ones too: never add the two. Then `surfaces`, the APIs with their operations, the resources and the dependency edges to probe; `questions`; `unknowns`; and `confidence`, how complete the declarations around the target are, which says nothing of how likely a failure is.',
      `${LABELS} ${BLAST_RADIUS}`,
      `${DECLARED} Read \`unknowns\` before concluding, and repeat those that bear on the conclusion. Components of an excluded type are in no count: \`analysis\` names the types, \`throughExcludedType\` the ones that dependency chains cross. The operations of an API are not ranked, and the catalog does not say which of them are used.`,
      `\`listLimit\` bounds each list that stands beside its count. ${shortened('listLimit')} ${CUT}`,
      'Always left out: `parts` and `ids` of each question and each unknown, which repeat what its `text` says.',
      `Use \`list-targets\` to find the ref, \`get-neighbourhood\` for the edges around the target, and \`find-path\` for how one entity requires another. ${CATALOG_TEXT}`,
    ].join('\n\n'),
    parameters: z =>
      z.object({
        ref: entityRef(
          z,
          'ref',
          `The target: a component whose type is not excluded, an API or a resource of the snapshot. ${NOT_EXCLUDED}`,
        ),
        listLimit: listLimit(z),
        snapshot: snapshot(z),
      }),
    route: '/api/v1/dossier',
    query: (input, limit) => ({ ...input, listLimit: limit }),
    limitedBy: 'listLimit',
    reduce: reduceDossier,
    command: 'target dossier <ref> --format json',
    instead:
      'Two tools still answer about the entity: `list-targets`, with its name in `q`, gives its labels and its exact counts, and `get-neighbourhood` what stands around it.',
  });
}

/**
 * Cuts the two lists the route gives whole. Every other list it shortened itself, under the exact
 * count beside it: none is touched here, and none of their lengths is a total.
 */
function reduceDossier(
  answer: AnswerOf<'/api/v1/dossier'>,
  limit: number,
  cut: Cut[],
): Output {
  const { surfaces } = answer;
  return {
    ...answer,
    surfaces: {
      ...surfaces,
      apis: cutList(surfaces.apis, limit, 'surfaces.apis', cut),
      resources: cutList(surfaces.resources, limit, 'surfaces.resources', cut),
    },
    questions: answer.questions.map(withoutRepetition),
    unknowns: answer.unknowns.map(withoutRepetition),
  };
}

function withoutRepetition<T extends { parts: unknown; ids: unknown }>({
  parts: _parts,
  ids: _ids,
  ...kept
}: T): Omit<T, 'parts' | 'ids'> {
  return kept;
}
