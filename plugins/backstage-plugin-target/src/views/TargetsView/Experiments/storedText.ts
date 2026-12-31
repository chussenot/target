import type { ProposalOrigin, ResultEntry, StoredProposal } from '../../../api';

/** The digits of a digest the engine of a package is named with: enough to tell versions apart. */
const DIGEST_START = 12;

/** The start of a digest. */
export const digestStart = (digest: string) => digest.slice(0, DIGEST_START);

/** What each origin means, in words. The outcome itself is shown as the API gives it. */
export const ORIGIN_WORDS: Record<ProposalOrigin['outcome'], string> = {
  current:
    'On the snapshot of this view the target still carries the label this proposal comes from, with the same evidence, under the same configuration.',
  changed:
    'On the snapshot of this view the label this proposal comes from, its evidence or the configuration differs:',
  gone: 'The snapshot of this view does not hold the target of this proposal.',
  unknown: 'No snapshot was there to compare with.',
};

/** How many results a proposal has, by version. What they read is said in their own blocks. */
export function resultsText(results: StoredProposal['results']): string {
  if (results.length === 0) {
    return 'No result file names this proposal.';
  }
  const made = results.filter(({ version }) => version === 'this').length;
  return `${made} for this version of the proposal, ${
    results.length - made
  } for another version. Each has a block of its own below.`;
}

/** Which version of the stored proposal a result was made for. */
export function versionText(version: ResultEntry['version']): string {
  switch (version) {
    case 'this':
      return 'made for this version of the proposal';
    case 'another':
      return 'made for another version of the proposal';
    default:
      return 'made for a proposal that is not listed';
  }
}

/** The sentence of the package README about the owner of the workload (ADR 0023). */
export const noOptIn = (litmusVersion: string) =>
  `Litmus ${litmusVersion} has no opt-in of the workload: any pod the selector matches, in a namespace where the service account may delete pods, can be deleted.`;

/** The name and the directory a file of a package has: its path, cut at the last `/`. */
export function splitPath(path: string): { directory: string; name: string } {
  const cut = path.lastIndexOf('/') + 1;
  return { directory: path.slice(0, cut), name: path.slice(cut) };
}
