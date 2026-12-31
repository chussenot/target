import type { AnswerOf, QueryOf } from '../client';
import {
  entityRefs,
  oneOf,
  snapshot,
  someOf,
  text,
  wholeNumber,
} from './parameters';
import {
  BLAST_RADIUS,
  CATALOG_TEXT,
  DECLARED,
  LABELS,
  shortened,
} from './readingRules';
import type { Output } from './reduction';
import {
  registerReadAction,
  type ReadActionServices,
} from './registerReadAction';

type Query = QueryOf<'/api/v1/targets'>;

export const SORTS = [
  'blast-radius',
  '-blast-radius',
  'exposure',
  '-exposure',
  'fan-in',
  '-fan-in',
  'fan-out',
  '-fan-out',
  'depth-above',
  '-depth-above',
  'depth-below',
  '-depth-below',
  'betweenness',
  '-betweenness',
  'dependent-systems',
  '-dependent-systems',
  'dependent-owners',
  '-dependent-owners',
] as const satisfies readonly Query['sort'][];

export const LABEL_IDS = [
  'cluster-coupling',
  'cycle-member',
  'fan-in-hub',
  'fan-out-hub',
  'potential-spof',
  'shared-api',
  'shared-resource',
  'transit-point',
] as const satisfies readonly NonNullable<Query['label']>[number][];

export function registerListTargets(services: ReadActionServices): void {
  registerReadAction(services, {
    name: 'list-targets',
    title: 'Targets of the declared dependency graph',
    description: [
      'Answers which components, APIs and resources stand out in the declared dependency graph, on one dimension at a time, and finds an entity by a part of its name.',
      'Returns in `data`: `targets`, one page of rows in the order asked, each with its ref, owner, system and domain, its blast radius, exposure, fan-in, fan-out, depths and betweenness with their ranks, and its labels; `matched`, how many targets the filters keep, on every page together; `total`, how many the snapshot has; `labelCounts`, over the whole snapshot; and `nextCursor`, present when more rows follow. The dimensions are never combined into one, and no order is the right one: say which was used.',
      `${LABELS} ${BLAST_RADIUS}`,
      DECLARED,
      `To read on, pass \`nextCursor\` as \`cursor\` with the same \`sort\` and filters: following it gives every target once. ${shortened('limit')} Rows are never cut: \`cut\` is empty. To read more, follow the cursor.`,
      'Always left out: `facets`, `groups`, and the `rule` and `evidence` of each label. `get-dossier` gives the rule and the evidence of the labels of one target.',
      `Use \`get-dossier\` for why one target stands out and what requires it, and \`get-neighbourhood\` for what is around it. ${CATALOG_TEXT}`,
    ].join('\n\n'),
    parameters: z =>
      z.object({
        sort: oneOf(
          z,
          'sort',
          SORTS,
          'The one dimension that orders the rows: the smallest value first, or the greatest first with a leading `-`. Equal values are in the order of their refs.',
        ).default('-blast-radius'),
        kind: someOf(
          z,
          'kind',
          ['component', 'api', 'resource'],
          'Keep the targets of one of these kinds.',
        ),
        system: entityRefs(z, 'system', 'Keep the targets that declare one of these systems.'),
        domain: entityRefs(
          z,
          'domain',
          'Keep the targets whose system declares one of these domains.',
        ),
        owner: entityRefs(z, 'owner', 'Keep the targets that declare one of these owners.'),
        label: someOf(
          z,
          'label',
          LABEL_IDS,
          'Keep the targets that carry one of these labels.',
        ),
        q: text(
          z,
          'q',
          128,
          'Keep the targets whose name or title holds this text, whatever the case. At most 128 characters.',
        ),
        limit: wholeNumber(z, 'limit', 25, 10, 'The most rows of the page.'),
        cursor: text(
          z,
          'cursor',
          512,
          'The `nextCursor` of the page before, as it was given. Send it with the same `sort` and filters: it is bound to them and to its snapshot.',
        ),
        snapshot: snapshot(z),
      }),
    route: '/api/v1/targets',
    query: (input, limit) => ({ ...input, limit }),
    limitedBy: 'limit',
    reduce: withoutRepetitions,
    command: 'target targets --format json',
  });
}

/** Leaves out what ADR 0033 names, and nothing else. */
function withoutRepetitions({
  data: { facets: _facets, groups: _groups, ...data },
  ...answer
}: AnswerOf<'/api/v1/targets'>): Output {
  return {
    ...answer,
    data: {
      ...data,
      targets: data.targets.map(target => ({
        ...target,
        labels: target.labels.map(
          ({ rule: _rule, evidence: _evidence, ...label }) => label,
        ),
      })),
    },
  };
}
