import { useApi } from '@backstage/frontend-plugin-api';
import { Text } from '@backstage/ui';
import { useCallback } from 'react';
import { targetApiRef, type ResultEntry } from '../../../api';
import { LoadingState } from '../../../components';
import { useRequest } from '../../../hooks/useRequest';
import { cell, Facts, Id } from '../DossierPanel/parts';
import { Block, NoAnswer, Sentences, wordCell } from './parts';
import { digestStart, versionText } from './storedText';

/** The results that name a stored proposal, in the order of the API, one block each. */
export function ProposalResults(props: { id: string; onStale: () => void }) {
  const { id, onStale } = props;
  const api = useApi(targetApiRef);
  const request = useCallback(() => api.listResults({ proposal: id }), [api, id]);
  const answer = useRequest(request);
  if (answer.status === 'loading') {
    return <LoadingState what="the results" />;
  }
  if (answer.status === 'failed') {
    return (
      <NoAnswer
        error={answer.error}
        onRetry={answer.retry}
        onStale={onStale}
        absent="This TARGET service gives no result: its version has no such route."
      />
    );
  }
  return (
    <>
      <Text as="p" variant="body-small">
        A result is what one run gave, once, in one environment. It changes no label
        and no rank.
      </Text>
      {answer.value.data.results.map(entry => (
        <Result key={entry.file} id={id} entry={entry} />
      ))}
    </>
  );
}

/** The workloads a run selected, by kind and name. An older file names none. */
const workloads = (result: ResultEntry['result']) =>
  result.workloads?.map(({ kind, name }) => `${kind} ${name}`).join(', ') ||
  'none named';

/**
 * What one run gave, with its limits, in the words of its file. Nothing of the target stands
 * here: a result says nothing of a label.
 */
function Result(props: { id: string; entry: ResultEntry }) {
  const { file, version, summary, result } = props.entry;
  return (
    <Block
      kind="result"
      title={`Result of one run of ${props.id}, ${versionText(version)}`}
    >
      <Text as="p" variant="body-medium">
        {summary}
      </Text>
      <Facts
        facts={[
          { name: 'Reading', value: result.reading },
          { name: 'Verdict, as Litmus gave it', value: result.verdict },
          {
            name: 'Time of the run',
            value:
              result.time.kind === 'chaosEngine'
                ? `${result.time.at}, read from the ChaosEngine`
                : 'not known',
          },
          // For a person to check: the selector of the proposal gives no name to compare with.
          { name: 'Workloads Litmus says it selected', value: workloads(result) },
          {
            name: 'Digest it was made for starts with',
            value: digestStart(result.proposalDigest),
          },
          { name: 'File', value: file },
        ]}
      />
      <Sentences
        label="Why it reads so, with its limits"
        sentences={result.explanation}
      />
      <div>
        <table aria-label="Probes of the run" style={{ borderCollapse: 'collapse' }}>
          <thead>
            <tr>
              {['Probe', 'Role', 'Verdict, as Litmus gave it'].map(name => (
                <th key={name} scope="col" style={cell}>
                  {name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {result.probes.map((probe, index) => (
              <tr key={`${index} ${probe.name}`}>
                <th scope="row" style={{ ...cell, fontWeight: 'normal' }}>
                  <Id>{probe.name}</Id>
                </th>
                <td style={wordCell}>{probe.role}</td>
                <td style={cell}>{probe.verdict}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </Block>
  );
}
