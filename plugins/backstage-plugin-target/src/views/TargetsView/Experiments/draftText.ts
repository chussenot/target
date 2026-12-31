import type {
  Label,
  LabelId,
  Proposal,
  ProposalFault,
  ProposalProbe,
  ProposalResolutionEntry,
} from '../../../api';

/** What the table of the facts shows where the proposal holds no value. */
export const NO_VALUE = 'no value';

/** The display text of a label, as the dossier of the target gives it. */
export function labelText(
  id: LabelId,
  labels: readonly Pick<Label, 'id' | 'displayText'>[],
): string {
  return labels.find(label => label.id === id)?.displayText ?? id;
}

/** The facts of the workload, by the path an entry of `resolution` names them with. */
const WORKLOAD: ReadonlyMap<string, { name: string; key: keyof Proposal['workload'] }> =
  new Map([
    ['workload.environment', { name: 'Environment', key: 'environment' }],
    ['workload.namespace', { name: 'Namespace', key: 'namespace' }],
    ['workload.kind', { name: 'Kind of the workload', key: 'kind' }],
    ['workload.selector', { name: 'Pod selector', key: 'selector' }],
    ['workload.serviceAccount', { name: 'Service account', key: 'serviceAccount' }],
  ]);

/** The probe whose URL an entry of `resolution` is about, by its path. */
function probeOf(proposal: Proposal, field: string): ProposalProbe | undefined {
  const index = /^validation\.probes\[(\d+)\]\.url$/.exec(field)?.[1];
  return index === undefined ? undefined : proposal.validation.probes[Number(index)];
}

/** The name of a fact for people; its path when this version of the plugin knows no name. */
export function factName(proposal: Proposal, field: string): string {
  const probe = probeOf(proposal, field);
  return probe
    ? `URL of the probe ${probe.name}`
    : (WORKLOAD.get(field)?.name ?? field);
}

/** The value the proposal holds for a fact. A suggestion is not one. */
export function factValue(proposal: Proposal, field: string): string | undefined {
  const key = WORKLOAD.get(field)?.key;
  return key ? proposal.workload[key] : probeOf(proposal, field)?.url;
}

/** The entries that hold a guess, to be drawn apart from the values. */
export function suggestions(proposal: Proposal): ProposalResolutionEntry[] {
  return proposal.resolution.filter(({ source }) => source === 'inferred');
}

/**
 * The facts that block an export of a draft: those the draft itself marks `inferred` or
 * `missing`, in its order. The answer to a draft lists no reason apart from them. A stored
 * proposal can be incomplete for another reason, and the API states its completeness.
 */
export function exportBlockers(proposal: Proposal): ProposalResolutionEntry[] {
  return proposal.resolution.filter(
    ({ source }) => source === 'inferred' || source === 'missing',
  );
}

const seconds = (count: number) => `${count} ${count === 1 ? 'second' : 'seconds'}`;

/** What is done to the workload, on one line. */
export function faultText(fault: ProposalFault): string {
  const scope =
    fault.scope.kind === 'percent'
      ? `${fault.scope.percent} percent of the selected pods`
      : 'one pod';
  return `${fault.kind}: ${scope} at each round, for ${seconds(
    fault.durationSeconds,
  )}, a round every ${seconds(fault.intervalSeconds)}`;
}

/** What a probe asks and how often, on one line. */
export function probeText(probe: ProposalProbe): string {
  return `${probe.method}, expecting status ${probe.expectedStatus}, every ${seconds(
    probe.intervalSeconds,
  )}, each request at most ${seconds(probe.timeoutSeconds)}, ${probe.attempts} ${
    probe.attempts === 1 ? 'attempt' : 'attempts'
  }`;
}
