import { Button, Flex, Text } from '@backstage/ui';
import { useState, type ReactNode } from 'react';
import { LoadingState, ProblemState } from '../../../components';
import { useRequest } from '../../../hooks/useRequest';
import { Id } from '../DossierPanel/parts';
import { Source } from './parts';

type YamlOf = {
  /** What the YAML is, as its name for a screen reader: `The draft`. */
  name: string;
  /** What the names of the controls end with, to tell two proposals apart. */
  of?: string;
  /** The snapshot the proposal names in its own origin. */
  snapshotId: string;
  /** Reads the text. Held by `useCallback`. */
  request: () => Promise<string>;
  onStale: () => void;
};

const ending = (of?: string) => (of ? ` of ${of}` : '');

/** The YAML of a proposal, read from the API when asked for, and what stands beside it. */
export function YamlToCopy(props: YamlOf & { children?: ReactNode }) {
  const { children, ...yaml } = props;
  const [shown, setShown] = useState(false);
  return (
    <Flex direction="column" gap="2" data-testid="target-experiments-yaml">
      <Flex gap="4" align="center" style={{ flexWrap: 'wrap' }}>
        <Button variant="secondary" size="small" onPress={() => setShown(!shown)}>
          {`${shown ? 'Hide' : 'Show'} the YAML${ending(yaml.of)}`}
        </Button>
        {children}
      </Flex>
      {shown && <YamlText {...yaml} />}
    </Flex>
  );
}

/**
 * The bytes the API sent, in a `pre` and as characters, and the way to copy them. The snapshot
 * beside them is read from the proposal: the Backstage proxy removes the response header of
 * the service that names it.
 */
function YamlText(props: YamlOf) {
  const { name, of, snapshotId, request, onStale } = props;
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
    return <LoadingState what="the YAML" />;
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
          {`Copy the YAML${ending(of)}`}
        </Button>
        <Text variant="body-small" role="status">
          {copied === true && 'Copied.'}
          {copied === false &&
            'The browser did not allow the copy: select the text and copy it.'}
        </Text>
      </Flex>
      <Source label={`${name} as YAML`}>{yaml.value}</Source>
    </>
  );
}
