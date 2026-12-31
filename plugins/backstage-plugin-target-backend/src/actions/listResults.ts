import { listLimit, proposalId } from './parameters';
import {
  CUT,
  EXECUTES_NOTHING,
  FILE_TEXT,
  NO_DIRECTORY,
  OUTCOME,
  shortened,
} from './readingRules';
import { cutLists } from './reduction';
import {
  registerReadAction,
  type ReadActionServices,
} from './registerReadAction';

export function registerListResults(services: ReadActionServices): void {
  registerReadAction(services, {
    name: 'list-results',
    title: 'Results of one experiment proposal',
    description: [
      'Answers what was observed when somebody ran the experiment of one proposal: every result file that names it.',
      'Returns in `data`: `proposalId` and `results`, those of the version stored first. Each has its `file`; `version`, `this` when it was made for the version of the proposal that is stored and `another` when the text has changed since; a `summary`; and the `result`, with its `reading`, the `explanation` of that reading and of what it leaves open, the probes, the counters and the workloads selected.',
      `${OUTCOME} Give the \`explanation\` with the reading, and say which version it was made for.`,
      `${EXECUTES_NOTHING} The run was made by somebody else, who attached its result.`,
      `An empty list means that no result names the id, not that no experiment was run; an id nobody stored gives one too. ${NO_DIRECTORY}`,
      `This answer names no snapshot, since it depends on none: the tool takes no \`snapshot\`. Each list is shortened to \`listLimit\` items. ${shortened('listLimit')} ${CUT}`,
      `Use \`list-proposals\` for the ids and \`get-proposal\` for the hypothesis a result is about. ${FILE_TEXT}`,
    ].join('\n\n'),
    parameters: z =>
      z.object({
        proposal: proposalId(
          z,
          'proposal',
          'The proposal whose results to list, stored or not.',
        ),
        listLimit: listLimit(z),
      }),
    route: '/api/v1/results',
    query: ({ proposal }) => ({ proposal }),
    limitedBy: 'listLimit',
    // The route gives every list of `data` whole.
    reduce: (answer, limit, cut) => ({
      ...answer,
      data: cutLists(answer.data, limit, 'data', cut),
    }),
  });
}
