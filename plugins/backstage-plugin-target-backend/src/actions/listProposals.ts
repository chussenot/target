import { entityRef, listLimit, snapshot } from './parameters';
import {
  CUT,
  EXECUTES_NOTHING,
  FILE_TEXT,
  NO_DIRECTORY,
  OUTCOME,
  shortened,
} from './readingRules';
import { cutList, cutLists, cutOpenList } from './reduction';
import {
  registerReadAction,
  type ReadActionServices,
} from './registerReadAction';

/**
 * The most files the service reads. Those after them are left aside and listed up to a bound:
 * a longer list of unread files may not be whole.
 */
const MAX_FILES_READ = 1_000;

export function registerListProposals(services: ReadActionServices): void {
  registerReadAction(services, {
    name: 'list-proposals',
    title: 'Stored experiment proposals',
    description: [
      'Answers which experiment proposals are stored, whether each is complete, whether its origin still holds, and what its results are.',
      'Returns in `data`: `proposals`, sorted by id, each with its file, id, digest, title, `targetRef` and `labelId`, and three facts read separately: `completeness`, with what a person still has to supply; `origin`, whether the label it comes from still holds on the snapshot; and `results`, a summary of each result attached to it. Then `resultsWithoutProposal`; `duplicates`, the ids that more than one file holds, none of which is served; and `unread`, the files that could not be read, with their reasons.',
      `A proposal is a file to review, not a run: a stored one, even complete, says nothing of whether somebody approved or ran it. ${EXECUTES_NOTHING}`,
      `${OUTCOME} A proposal without a result was not observed, which says nothing for or against its hypothesis.`,
      `${NO_DIRECTORY} With \`ref\`, only \`proposals\` is filtered: the files of the other lists name no target.`,
      `Each list is shortened to \`listLimit\` items. ${shortened('listLimit')} ${CUT} Past 1,000 unread files the service may list no more: \`cut\` then gives \`atLeast\` in place of \`total\`, and the last file given is the last it listed, whose reason says how many come after it.`,
      `Use \`get-proposal\` for the whole text of one or for the draft of a target that has none, and \`list-results\` for the results of one with their probes. ${FILE_TEXT}`,
    ].join('\n\n'),
    parameters: z =>
      z.object({
        ref: entityRef(
          z,
          'ref',
          'Keeps the proposals made for this target, which is in the snapshot. Without it, every stored proposal is listed, those whose target left the snapshot included.',
        ).optional(),
        listLimit: listLimit(z),
        snapshot: snapshot(z),
      }),
    route: '/api/v1/proposals',
    query: ({ ref, snapshot: id }) => ({ ref, snapshot: id }),
    limitedBy: 'listLimit',
    reduce: (answer, limit, cut) => {
      const { unread, ...whole } = answer.data;
      return {
        ...answer,
        data: {
          ...cutLists(whole, limit, 'data', cut),
          // The reasons of a file are at most eleven, and the last says when there are more.
          unread: (unread.length > MAX_FILES_READ ? cutOpenList : cutList)(
            unread,
            limit,
            'data.unread',
            cut,
          ),
        },
      };
    },
    command: 'target proposal status --format json',
  });
}
