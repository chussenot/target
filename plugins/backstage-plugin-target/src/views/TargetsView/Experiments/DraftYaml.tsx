import { useApi } from '@backstage/frontend-plugin-api';
import { Link } from '@backstage/ui';
import { useCallback } from 'react';
import { targetApiRef, type LabelId, type Proposal } from '../../../api';
import { COMPLETE_A_DRAFT_URL } from '../../../documentation';
import { YamlToCopy } from './YamlToCopy';

/** The YAML of the draft, to copy, with the way to complete it beside it. */
export function DraftYaml(props: {
  target: string;
  label: LabelId;
  /** The draft the YAML is another form of: it names its own snapshot. */
  proposal: Proposal;
  onStale: () => void;
}) {
  const { target, label, proposal, onStale } = props;
  const { snapshotId } = proposal.origin;
  const api = useApi(targetApiRef);
  const request = useCallback(
    () => api.getProposalYaml({ ref: target, label, snapshot: snapshotId }),
    [api, target, label, snapshotId],
  );
  return (
    <YamlToCopy
      name="The draft"
      snapshotId={snapshotId}
      request={request}
      onStale={onStale}
    >
      <HowToComplete />
    </YamlToCopy>
  );
}

/** The way to complete a proposal: a change to a file, made elsewhere. */
export function HowToComplete() {
  return (
    <Link href={COMPLETE_A_DRAFT_URL} target="_blank" rel="noreferrer">
      How to complete a draft, outside this page
    </Link>
  );
}
