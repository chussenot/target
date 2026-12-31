import { useApi } from '@backstage/frontend-plugin-api';
import { Text } from '@backstage/ui';
import { useCallback } from 'react';
import {
  targetApiRef,
  type Label,
  type StoredProposalsResponse,
} from '../../../api';
import { LoadingState } from '../../../components';
import { useRequest } from '../../../hooks/useRequest';
import { LitmusPackage } from './LitmusPackage';
import { NoAnswer, Part, Sentences } from './parts';
import { ProposalResults } from './ProposalResults';
import { StoredProposal } from './StoredProposal';

/**
 * The stored proposals of the target, as the API lists them on the snapshot of the view. A
 * proposal, its package and its results are blocks side by side, never one inside another.
 */
export function StoredProposals(props: {
  target: string;
  labels: readonly Label[];
  snapshot: string;
  onStale: () => void;
}) {
  const { target, labels, snapshot, onStale } = props;
  const api = useApi(targetApiRef);
  const request = useCallback(
    () => api.listProposals({ ref: target, snapshot }),
    [api, target, snapshot],
  );
  const answer = useRequest(request);

  return (
    <div
      data-testid="target-experiments-stored"
      style={{
        display: 'flex',
        flexDirection: 'column',
        gap: 'var(--bui-space-3)',
        marginTop: 'var(--bui-space-3)',
      }}
    >
      <Text as="h4" variant="body-medium" weight="bold">
        Stored proposals of this target
      </Text>
      {answer.status === 'loading' && <LoadingState what="the stored proposals" />}
      {answer.status === 'failed' && (
        <NoAnswer
          error={answer.error}
          onRetry={answer.retry}
          onStale={onStale}
          absent="This TARGET service lists no stored proposal: its version has no such route."
        />
      )}
      {answer.status === 'ready' && (
        <>
          <Listed data={answer.value.data} />
          {answer.value.data.proposals.map(proposal => (
            <div
              key={proposal.id}
              style={{
                display: 'flex',
                flexDirection: 'column',
                gap: 'var(--bui-space-3)',
              }}
            >
              <StoredProposal
                proposal={proposal}
                labels={labels}
                snapshot={snapshot}
                onStale={onStale}
              />
              {proposal.completeness.outcome === 'complete' && (
                <LitmusPackage id={proposal.id} onStale={onStale} />
              )}
              {proposal.results.length > 0 && (
                <ProposalResults id={proposal.id} onStale={onStale} />
              )}
            </div>
          ))}
          <NotListed data={answer.value.data} />
        </>
      )}
    </div>
  );
}

/** Why the list is empty, when it is. */
function Listed(props: { data: StoredProposalsResponse['data'] }) {
  const { noDirectory, proposals } = props.data;
  if (noDirectory === undefined && proposals.length > 0) {
    return null;
  }
  return (
    <Text as="p" variant="body-small">
      {noDirectory ?? 'No stored proposal names this target as its origin.'}
    </Text>
  );
}

/**
 * The files of the directory that gave no proposal. The API cannot tell which target they are
 * about, so they are named under every target.
 */
function NotListed(props: { data: StoredProposalsResponse['data'] }) {
  const { duplicates, unread, resultsWithoutProposal } = props.data;
  const files = [
    {
      name: 'Files not read',
      sentences: unread.map(
        ({ file, reasons }) =>
          `${file}: ${reasons.map(({ message }) => message).join('; ')}`,
      ),
    },
    {
      name: 'Ids that several files have',
      sentences: duplicates.map(entry => `${entry.id}: ${entry.files.join(', ')}`),
    },
    {
      name: 'Results whose proposal is not listed',
      sentences: resultsWithoutProposal.map(({ file }) => file),
    },
  ].filter(({ sentences }) => sentences.length > 0);
  if (files.length === 0) {
    return null;
  }
  return (
    <div>
      <Text as="p" variant="body-small" color="secondary">
        The proposals directory also holds files that are shown under no target.
        One of them may be about this one.
      </Text>
      {files.map(({ name, sentences }) => (
        <Part key={name} title={name}>
          <Sentences label={name} sentences={sentences} />
        </Part>
      ))}
    </div>
  );
}
