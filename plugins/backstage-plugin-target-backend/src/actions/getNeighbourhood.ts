import type { QueryOf } from '../client';
import { entityRef, oneOf, snapshot, someOf, wholeNumber } from './parameters';
import { CATALOG_TEXT, DECLARED, shortened } from './readingRules';
import {
  registerReadAction,
  type ReadActionServices,
} from './registerReadAction';

type Query = QueryOf<'/api/v1/graph/neighborhood'>;

export const DIRECTIONS = [
  'dependents',
  'dependencies',
  'both',
] as const satisfies readonly Query['direction'][];

export const CLASSES = [
  'technical',
  'infrastructure',
  'api-consumption',
  'api-provision',
] as const satisfies readonly NonNullable<Query['classes']>[number][];

export function registerGetNeighbourhood(services: ReadActionServices): void {
  registerReadAction(services, {
    name: 'get-neighbourhood',
    title: 'Declared graph around an entity',
    description: [
      'Answers what stands around one component, API or resource in the declared dependency graph, up to 3 edges away, as nodes and edges.',
      'Returns in `data`: `nodes`, each with its distance from the centre, its owner, system and domain, its label ids and `hiddenNeighbors`; `edges`, where `source` requires `target`, so that a failure travels from `target` to `source`; `returned`, how many of each; `hiddenEdges`; `truncated`; and `truncatedBy`, with `depth` when neighbours stand further than asked and `limit` when the answer is full.',
      'When `truncatedBy` holds `limit`, never conclude that nothing depends on the entity. Around a node, what it requires is returned before what requires it: with `direction` `both`, a full answer can hold no dependent at all while dependents exist, and `hiddenNeighbors` of the centre counts the two together. Ask again one direction at a time, `dependents` then `dependencies`. If that is still full, `get-dossier` gives the exact number of dependents.',
      `${DECLARED} The nodes are not a blast radius, which is not bounded by a depth, and no node or edge here is more important than another.`,
      `\`limit\` bounds nodes and edges together, and the centre is always returned. ${shortened('limit')} The service shortens this answer, never this tool: \`cut\` is empty.`,
      `Use \`get-dossier\` for the counts and the labels of the entity with their evidence, and \`find-path\` for how one entity requires another. ${CATALOG_TEXT}`,
    ].join('\n\n'),
    parameters: z =>
      z.object({
        ref: entityRef(
          z,
          'ref',
          'The centre: a component, an API or a resource of the snapshot.',
        ),
        depth: wholeNumber(
          z,
          'depth',
          3,
          1,
          'How many declared edges away from the centre to go.',
        ),
        direction: oneOf(
          z,
          'direction',
          DIRECTIONS,
          'Which way to go: `dependents`, towards what requires the centre; `dependencies`, towards what the centre requires; `both`, by default. With `both`, dependencies come first and can fill the answer.',
        ).default('both'),
        classes: someOf(
          z,
          'classes',
          CLASSES,
          'The classes of dependency followed and returned. All four by default.',
        ),
        limit: wholeNumber(
          z,
          'limit',
          100,
          100,
          'The most elements returned, nodes and edges together.',
        ),
        snapshot: snapshot(z),
      }),
    route: '/api/v1/graph/neighborhood',
    query: (input, limit) => ({ ...input, limit }),
    limitedBy: 'limit',
  });
}
