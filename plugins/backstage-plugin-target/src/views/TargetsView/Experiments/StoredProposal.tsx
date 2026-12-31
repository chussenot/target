import { useApi } from '@backstage/frontend-plugin-api';
import { Text } from '@backstage/ui';
import { useCallback, type ReactNode } from 'react';
import {
  targetApiRef,
  type Label,
  type StoredProposal as Stored,
} from '../../../api';
import { Facts } from '../DossierPanel/parts';
import { HowToComplete } from './DraftYaml';
import { labelText } from './draftText';
import { Block, Part, Sentences } from './parts';
import { digestStart, ORIGIN_WORDS, resultsText } from './storedText';
import { YamlToCopy } from './YamlToCopy';

/**
 * One stored proposal: which file and which version it is, and its three facts, each in words
 * under a heading of its own. They are never folded into one: a complete proposal can have an
 * origin that changed, and a result says nothing of either. What a result reads is in the block
 * of the result, never here beside the label.
 */
export function StoredProposal(props: {
  proposal: Stored;
  labels: readonly Label[];
  snapshot: string;
  onStale: () => void;
}) {
  const { proposal, labels, snapshot, onStale } = props;
  const { id, completeness, origin, results } = proposal;
  const incomplete = completeness.outcome === 'incomplete';
  const api = useApi(targetApiRef);
  const request = useCallback(
    () => api.getStoredProposalYaml({ id, snapshot }),
    [api, id, snapshot],
  );

  return (
    <Block kind="proposal" title={`Stored proposal ${id}`}>
      <Text as="p" variant="body-medium">
        {proposal.title}
      </Text>
      <Facts
        facts={[
          { name: 'File', value: proposal.file },
          { name: 'Digest starts with', value: digestStart(proposal.digest) },
          { name: 'Made from the label', value: labelText(proposal.labelId, labels) },
        ]}
      />
      <div
        style={{
          display: 'grid',
          gridTemplateColumns: 'repeat(auto-fit, minmax(16rem, 1fr))',
          gap: 'var(--bui-space-4)',
        }}
      >
        <Fact title="Completeness" says={`completeness: ${completeness.outcome}`}>
          {incomplete ? (
            <Sentences
              label="What is left for a person"
              sentences={completeness.reasons.map(({ message }) => message)}
            />
          ) : (
            <Text as="p" variant="body-small">
              The file leaves nothing for a person to supply. This says nothing of
              whether the experiment may run.
            </Text>
          )}
        </Fact>
        <Fact title="Origin" says={`origin: ${origin.outcome}`}>
          <Text as="p" variant="body-small">
            {ORIGIN_WORDS[origin.outcome]}
          </Text>
          {origin.outcome === 'changed' && (
            <>
              <Sentences
                label="Differences of the origin"
                sentences={origin.differences.map(({ explanation }) => explanation)}
              />
              <Text as="p" variant="body-small">
                A rank or a population can change alone, for an entity added or
                removed anywhere in the catalog. Read each difference before you
                conclude anything about this target.
              </Text>
            </>
          )}
          <Text as="p" variant="body-small" color="secondary">
            {origin.notCompared}
          </Text>
        </Fact>
        <Fact
          title="Results"
          says={`results: ${results.length === 0 ? 'none' : results.length}`}
        >
          <Text as="p" variant="body-small">
            {resultsText(results)}
          </Text>
        </Fact>
      </div>
      <YamlToCopy
        name={`The stored proposal ${id}`}
        of={id}
        snapshotId={origin.proposalSnapshotId}
        request={request}
        onStale={onStale}
      >
        {incomplete && <HowToComplete />}
      </YamlToCopy>
    </Block>
  );
}

/** One of the three facts: its value in words, then what it means. */
function Fact(props: { title: string; says: string; children: ReactNode }) {
  return (
    <Part title={props.title} as="h6">
      <Text as="p" variant="body-medium">
        {props.says}
      </Text>
      {props.children}
    </Part>
  );
}
