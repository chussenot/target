import { useApi } from '@backstage/frontend-plugin-api';
import { Button, Text } from '@backstage/ui';
import { useCallback, useState } from 'react';
import {
  targetApiRef,
  type LitmusPackage as Package,
  type PackagedFile,
  type PackageRefusal,
} from '../../../api';
import { LoadingState } from '../../../components';
import { useRequest } from '../../../hooks/useRequest';
import { Facts, Id } from '../DossierPanel/parts';
import { Block, NoAnswer, Part, Sentences, Source } from './parts';
import { saveFile } from './saveFile';
import { digestStart, noOptIn, splitPath } from './storedText';

/** The Litmus package of a complete stored proposal, read from the API when asked for. */
export function LitmusPackage(props: { id: string; onStale: () => void }) {
  const { id, onStale } = props;
  const [shown, setShown] = useState(false);
  return (
    <Block kind="package" title={`Litmus package of ${id}`}>
      <Text as="p" variant="body-small">
        Files for a person to review. TARGET applies none of them.
      </Text>
      <div>
        <Button variant="secondary" size="small" onPress={() => setShown(!shown)}>
          {`${shown ? 'Hide' : 'Show'} the package of ${id}`}
        </Button>
      </div>
      {shown && <Content id={id} onStale={onStale} />}
    </Block>
  );
}

function Content(props: { id: string; onStale: () => void }) {
  const { id, onStale } = props;
  const api = useApi(targetApiRef);
  const request = useCallback(() => api.getPackage({ id }), [api, id]);
  const answer = useRequest(request);
  if (answer.status === 'loading') {
    return <LoadingState what="the package" />;
  }
  if (answer.status === 'failed') {
    return (
      <NoAnswer
        error={answer.error}
        onRetry={answer.retry}
        onStale={onStale}
        absent="This TARGET service gives no package: its version has no such route."
      />
    );
  }
  const { data } = answer.value;
  return data.outcome === 'package' ? (
    <Files content={data} />
  ) : (
    <Refusal refusal={data} />
  );
}

/** Every file, whole, with what a reader must know before using one. */
function Files(props: { content: Package }) {
  const { litmusVersion, proposalDigest, files } = props.content;
  return (
    <>
      <Text as="p" variant="body-small">
        The engine is stopped: it is written with <code>engineState: stop</code>. The
        README says what applying the files changes in the namespace.
      </Text>
      <Text as="p" variant="body-small">
        {noOptIn(litmusVersion)}
      </Text>
      <Facts
        facts={[
          { name: 'For Litmus', value: litmusVersion },
          {
            name: 'Digest of the proposal starts with',
            value: digestStart(proposalDigest),
          },
        ]}
      />
      {files.map(file => (
        <File key={file.path} file={file} />
      ))}
    </>
  );
}

/** One file as text, and the way to save it: the same characters, asked for once. */
function File(props: { file: PackagedFile }) {
  const { path, sha256, text } = props.file;
  const { directory, name } = splitPath(path);
  return (
    <Part title={path} as="h6">
      <div
        style={{
          display: 'flex',
          flexDirection: 'column',
          alignItems: 'start',
          gap: 'var(--bui-space-2)',
        }}
      >
        <Text as="p" variant="body-small" color="secondary">
          SHA-256 <Id>{sha256}</Id>
        </Text>
        <Button
          variant="secondary"
          size="small"
          onPress={() => saveFile(name, text)}
        >
          {`Download ${path}`}
        </Button>
        {directory && (
          <Text as="p" variant="body-small" color="secondary">
            Saved as <Id>{name}</Id>. The commands of the README expect it in{' '}
            <Id>{directory}</Id>.
          </Text>
        )}
        <Source label={`${path}, as text`}>{text}</Source>
      </div>
    </Part>
  );
}

/** Why there is no package, in the words of the API: an expected answer. */
function Refusal(props: { refusal: PackageRefusal }) {
  const { reason, explanation, reasons } = props.refusal;
  const fields = [...new Set(reasons.map(({ field }) => field))].filter(Boolean);
  return (
    <Part title="No package is given for this proposal" as="h6">
      <Text as="p" variant="body-small">
        {explanation}
      </Text>
      <Text as="p" variant="body-small" color="secondary">
        Reason: <code>{reason}</code>
      </Text>
      {fields.length > 0 && (
        <>
          <Text as="p" variant="body-small" color="secondary">
            Fields the reason concerns:
          </Text>
          <Sentences label="Fields the reason concerns" sentences={fields} />
        </>
      )}
    </Part>
  );
}
