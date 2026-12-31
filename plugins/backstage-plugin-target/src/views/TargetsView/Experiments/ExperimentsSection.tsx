import { useApi } from '@backstage/frontend-plugin-api';
import { Text } from '@backstage/ui';
import { useCallback, useState } from 'react';
import {
  targetApiRef,
  type DraftRefusal,
  type Label,
  type LabelId,
  type TargetApiError,
} from '../../../api';
import { LoadingState, ProblemState } from '../../../components';
import { useRequest } from '../../../hooks/useRequest';
import { RefList, Section } from '../DossierPanel/parts';
import { DraftProposal } from './DraftProposal';

/** The problem type of a path the service does not have. */
const ROUTE_NOT_FOUND = 'urn:target:problem:route-not-found';

/**
 * The experiments of the selected target: the draft of a proposal the API makes for it, or the
 * reason why it makes none, on the snapshot of the view. It reads and shows. Completing a draft
 * is a change to a file, made outside the plugin.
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
      caption="A question the labels of this target raise, written as a draft for a person to complete. TARGET runs no experiment: it stores nothing here and changes nothing."
    >
      {answer.status === 'loading' && <LoadingState what="the draft proposal" />}
      {answer.status === 'failed' && (
        <NoAnswer error={answer.error} onRetry={answer.retry} onStale={onStale} />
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
    </Section>
  );
}

/**
 * What is shown when no answer came. A service older than the plugin has no such route: that
 * is said in words, as the rest of the dossier is whole. Anything else is an error.
 */
function NoAnswer(props: {
  error: TargetApiError;
  onRetry: () => void;
  onStale: () => void;
}) {
  const { error, onRetry, onStale } = props;
  if (error.problemType === ROUTE_NOT_FOUND) {
    return (
      <Text as="p" variant="body-small" data-testid="target-experiments-absent">
        This TARGET service gives no experiment proposal: its version has no such
        route. The dossier above is whole.
      </Text>
    );
  }
  return <ProblemState error={error} onRetry={onRetry} onReload={onStale} />;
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
