import { LABEL_IDS } from './listTargets';
import { edgeId, entityRef, oneOf, proposalId, snapshot } from './parameters';
import {
  DECLARED,
  EXECUTES_NOTHING,
  FILE_TEXT,
  NOT_EXCLUDED,
  OUTCOME,
} from './readingRules';
import { BUDGET } from './reduction';
import {
  registerReadAction,
  type ReadActionServices,
} from './registerReadAction';

export function registerGetProposal(services: ReadActionServices): void {
  registerReadAction(services, {
    name: 'get-proposal',
    title: 'One experiment proposal, stored or drafted',
    description: [
      'Answers what an experiment on a target would test and what is missing before a person could prepare it. With `id`, the stored proposal of that id. With `ref`, a draft made now from the label of a target, or the reason why there is none. With `edge`, always a refusal that says why.',
      `TARGET drafts and never runs an experiment. ${EXECUTES_NOTHING} A proposal is a file to review, not a run, and a draft is stored nowhere: this call writes nothing.`,
      'A draft returns in `data` `outcome` `draft`, `label`, `otherLabels`, `digest` and `proposal`: the hypothesis with what would support or contradict it, the workload, the fault, the probes, the safety limits, and `resolution`, which gives the source of each fact. A fact `declared` was read from the catalog, and a person wrote one that is `supplied`. The value of one that is `inferred` or `missing` is absent, and a person must supply it: list these when asked what is missing. A draft is incomplete by design.',
      'A refusal is an answer, not an error: `outcome` `refusal`, a stable `reason` and an `explanation`. Give the explanation, and do not write an experiment in its place. A target of an unsupported label, an API with more than one declared provider and a member of a cycle each give one.',
      `A stored proposal returns \`file\`, \`digest\`, \`completeness\`, \`origin\`, \`results\` and \`proposal\`. ${OUTCOME}`,
      `Every blast radius it repeats is an upper bound over declared dependencies. ${DECLARED}`,
      `A proposal is given whole or not at all, never in part: one of more than ${BUDGET.toLocaleString('en-US')} characters is refused with its size and the route that holds it. No tool gives the Litmus package of a complete proposal: exported, run once on kind; not yet run by the operator.`,
      `Use \`list-proposals\` for the ids and what each one lacks, \`list-results\` for the results with their probes, and \`get-dossier\` for why the target carries its label. ${FILE_TEXT}`,
    ].join('\n\n'),
    parameters: z =>
      z.object({
        id: proposalId(
          z,
          'id',
          'The stored proposal to give. Exactly one of `id`, `ref` and `edge`.',
        ).optional(),
        ref: entityRef(
          z,
          'ref',
          `The target to draft for: a component whose type is not excluded, an API or a resource of the snapshot. ${NOT_EXCLUDED} Exactly one of \`id\`, \`ref\` and \`edge\`.`,
        ).optional(),
        edge: edgeId(
          z,
          'edge',
          'The dependency edge asked about, always answered by a refusal with its reason. Exactly one of `id`, `ref` and `edge`.',
        ).optional(),
        label: oneOf(
          z,
          'label',
          LABEL_IDS,
          'The label the draft is for, only with `ref` or `edge`. Without it, the first the target carries of `potential-spof`, `fan-in-hub` and `transit-point`, or `shared-api` for an API.',
        ).optional(),
        snapshot: snapshot(z),
      }),
    together: ({ id, ref, edge, label }) => {
      if ([id, ref, edge].filter(value => value !== undefined).length !== 1) {
        return 'Refine the call: `get-proposal` takes exactly one of `id`, `ref` and `edge`.';
      }
      return id !== undefined && label !== undefined
        ? 'Refine the call: `label` goes with `ref` or `edge`. A stored proposal has its own.'
        : undefined;
    },
    route: '/api/v1/proposal',
    query: input => input,
    instead:
      '`list-proposals` still gives the title, the completeness and the results of a stored proposal.',
  });
}
