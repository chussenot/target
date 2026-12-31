import { useApi } from '@backstage/frontend-plugin-api';
import { Button, Flex, Link, Text } from '@backstage/ui';
import { useCallback, useState } from 'react';
import { targetApiRef, type LabelId, type Proposal } from '../../../api';
import { LoadingState, ProblemState } from '../../../components';
import { COMPLETE_A_DRAFT_URL } from '../../../documentation';
import { useRequest } from '../../../hooks/useRequest';
import { Id } from '../DossierPanel/parts';

type YamlOf = {
  target: string;
  label: LabelId;
  /** The draft the YAML is another form of: it names its own snapshot. */
  proposal: Proposal;
  onStale: () => void;
};

/** The YAML of the draft, read from the API when asked for. */
export function DraftYaml(props: YamlOf) {
  const [shown, setShown] = useState(false);
  return (
    <Flex direction="column" gap="2" data-testid="target-experiments-yaml">
      <Flex gap="4" align="center" style={{ flexWrap: 'wrap' }}>
        <Button variant="secondary" size="small" onPress={() => setShown(!shown)}>
          {shown ? 'Hide the YAML' : 'Show the YAML'}
        </Button>
        <Link href={COMPLETE_A_DRAFT_URL} target="_blank" rel="noreferrer">
          How to complete a draft, outside this page
        </Link>
      </Flex>
      {shown && <YamlText {...props} />}
    </Flex>
  );
}

/**
 * The bytes the API sent, in a `pre` and as characters, and the way to copy them. The snapshot
 * beside them is read from the proposal: the Backstage proxy removes the response header of
 * the service that names it.
 */
function YamlText(props: YamlOf) {
  const { target, label, proposal, onStale } = props;
  const { snapshotId } = proposal.origin;
  const api = useApi(targetApiRef);
  const request = useCallback(
    () => api.getProposalYaml({ ref: target, label, snapshot: snapshotId }),
    [api, target, label, snapshotId],
  );
  const yaml = useRequest(request);
  const [copied, setCopied] = useState<boolean>();
  const copy = async (text: string) => {
    try {
      // Absent where the page has no secure address: that is a refusal too.
      await navigator.clipboard.writeText(text);
      setCopied(true);
    } catch {
      setCopied(false);
    }
  };

  if (yaml.status === 'loading') {
    return <LoadingState what="the draft as YAML" />;
  }
  if (yaml.status === 'failed') {
    return (
      <ProblemState error={yaml.error} onRetry={yaml.retry} onReload={onStale} />
    );
  }
  return (
    <>
      <Text
        as="p"
        variant="body-small"
        color="secondary"
        data-testid="target-experiments-yaml-snapshot"
      >
        Made from snapshot <Id>{snapshotId}</Id>, as the proposal says itself.
      </Text>
      <Flex gap="3" align="center">
        <Button
          variant="secondary"
          size="small"
          onPress={() => copy(yaml.value)}
        >
          Copy the YAML
        </Button>
        <Text variant="body-small" role="status">
          {copied === true && 'Copied.'}
          {copied === false &&
            'The browser did not allow the copy: select the text and copy it.'}
        </Text>
      </Flex>
      <pre
        aria-label="The draft as YAML"
        style={{
          margin: 0,
          padding: 'var(--bui-space-3)',
          whiteSpace: 'pre-wrap',
          overflowWrap: 'anywhere',
          border: '1px solid var(--bui-border-1, currentColor)',
          fontFamily: 'var(--bui-font-monospace, monospace)',
          fontSize: 'var(--bui-font-size-2, 0.875rem)',
        }}
      >
        {yaml.value}
      </pre>
    </>
  );
}
