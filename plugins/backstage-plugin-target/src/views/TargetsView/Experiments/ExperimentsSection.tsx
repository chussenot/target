import { useApi } from '@backstage/frontend-plugin-api';
import { Text } from '@backstage/ui';
import { useCallback, useState } from 'react';
import {
  targetApiRef,
  type DraftRefusal,
  type Label,
  type LabelId,
} from '../../../api';
import { LoadingState } from '../../../components';
import { useRequest } from '../../../hooks/useRequest';
import { RefList, Section } from '../DossierPanel/parts';
import { DraftProposal } from './DraftProposal';
import { NoAnswer } from './parts';
import { StoredProposals } from './StoredProposals';

/**
 * The experiments of the selected target, on the snapshot of the view: the draft of a proposal
 * the API makes for it, or the reason why it makes none; then its stored proposals, each with
 * its package and its results. It reads and shows. Completing a draft is a change to a file,
 * made outside the plugin.
 */
export function ExperimentsSection(props: {
  target: string;
  /** The labels of the target, as its dossier gives them. */
  labels: readonly Label[];
  snapshot: string;
  onStale: () => void;
}) {
  const { target, labels, snapshot, onStale } = props;
  const api = useApi(targetApiRef);
  /** The label the user asked a draft for. Until then the API chooses it. */
  const [label, setLabel] = useState<LabelId>();
  const request = useCallback(
    () => api.getProposal({ ref: target, label, snapshot }),
    [api, target, label, snapshot],
  );
  const answer = useRequest(request);

  return (
    <Section
      id="experiments"
      title="Experiments"
      caption="A question the labels of this target raise, written as a draft for a person to complete. TARGET executes nothing and records no approval: a package is applied and started by a person, elsewhere."
    >
      {answer.status === 'loading' && <LoadingState what="the draft proposal" />}
      {answer.status === 'failed' && (
        <NoAnswer
          error={answer.error}
          onRetry={answer.retry}
          onStale={onStale}
          absent="This TARGET service gives no experiment proposal: its version has no such route. The dossier above is whole."
          testId="target-experiments-absent"
        />
      )}
      {answer.status === 'ready' &&
        (answer.value.data.outcome === 'draft' ? (
          <DraftProposal
            draft={answer.value.data}
            snapshot={answer.value.snapshot}
            target={target}
            labels={labels}
            chosen={label !== undefined}
            onChoose={setLabel}
            onStale={onStale}
          />
        ) : (
          <Refusal refusal={answer.value.data} />
        ))}
      <StoredProposals
        target={target}
        labels={labels}
        snapshot={snapshot}
        onStale={onStale}
      />
    </Section>
  );
}

/** The reason why no draft is given, in the words of the API: an expected answer. */
function Refusal(props: { refusal: DraftRefusal }) {
  const { reason, explanation, ids } = props.refusal;
  return (
    <div data-testid="target-experiments-refusal">
      <Text as="h4" variant="body-medium" weight="bold">
        No experiment is proposed for this target
      </Text>
      <Text as="p" variant="body-small">
        {explanation}
      </Text>
      <Text as="p" variant="body-small" color="secondary">
        Reason: <code>{reason}</code>
      </Text>
      {ids.length > 0 && <RefList label="Entities the reason cites" ids={ids} />}
    </div>
  );
}
