import { Badge, Button, Flex, Text } from '@backstage/ui';
import { useEffect, useRef, type ReactNode } from 'react';
import type {
  Draft,
  Label,
  LabelId,
  Proposal,
  ProposalResolutionEntry,
  SnapshotInfo,
} from '../../../api';
import { cell, Facts, Id } from '../DossierPanel/parts';
import { DraftYaml } from './DraftYaml';
import {
  exportBlockers,
  factName,
  factValue,
  faultText,
  labelText,
  NO_VALUE,
  probeText,
  suggestions,
} from './draftText';

/**
 * One draft, as the API gives it: the label it is for, the hypothesis, the fault, each fact
 * with its source, the suggestions apart from the values, what blocks an export, and the YAML
 * to copy. A block of its own, with a border: a proposal is not the label it comes from.
 */
export function DraftProposal(props: {
  draft: Draft;
  /** The snapshot of the envelope: the proposal itself holds no time. */
  snapshot: SnapshotInfo;
  target: string;
  labels: readonly Label[];
  /** Whether the user asked for this label: the reader is then moved to its draft. */
  chosen: boolean;
  onChoose: (label: LabelId) => void;
  onStale: () => void;
}) {
  const { draft, snapshot, target, labels, chosen, onChoose, onStale } = props;
  const { proposal } = draft;
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (chosen) {
      heading.current?.focus();
    }
  }, [chosen]);

  return (
    <div
      data-testid="target-experiments-draft"
      style={{
        display: 'flex',
        flexDirection: 'column',
        gap: 'var(--bui-space-3)',
        border: '1px dashed var(--bui-border-2, currentColor)',
        borderRadius: 'var(--bui-radius-2, 4px)',
        padding: 'var(--bui-space-3)',
      }}
    >
      <Text
        as="h4"
        variant="body-medium"
        weight="bold"
        ref={heading}
        tabIndex={-1}
      >
        Draft proposal for the label {labelText(draft.label, labels)}
      </Text>
      {draft.otherLabels.length > 0 && (
        <Flex gap="2" align="center" style={{ flexWrap: 'wrap' }}>
          <Text variant="body-small">This target gives another draft:</Text>
          {draft.otherLabels.map(other => (
            <Button
              key={other}
              variant="secondary"
              size="small"
              onPress={() => onChoose(other)}
            >
              Show the draft for {labelText(other, labels)}
            </Button>
          ))}
        </Flex>
      )}
      <Text as="p" variant="body-medium">
        {proposal.title}
      </Text>
      <Text as="p" variant="body-small">
        {proposal.description}
      </Text>
      <Facts
        facts={[
          { name: 'Proposal id', value: proposal.id },
          { name: 'Digest of this draft', value: draft.digest },
        ]}
      />
      <Hypothesis proposal={proposal} />
      <Part title="Fault">
        <Text as="p" variant="body-small">
          {faultText(proposal.fault)}
        </Text>
      </Part>
      <Part title="Observation">
        {proposal.validation.probes.map(probe => (
          <Text as="p" variant="body-small" key={probe.name}>
            Probe {probe.name} observes <Id>{probe.observes}</Id>:{' '}
            <span>{probeText(probe)}</span>
          </Text>
        ))}
        <Text as="p" variant="body-small">
          Recovery: the pods run again within{' '}
          {proposal.validation.recovery.withinSeconds} seconds.
        </Text>
      </Part>
      <Sources proposal={proposal} firstIngestedAt={snapshot.firstIngestedAt} />
      <Suggestions proposal={proposal} />
      <Blockers proposal={proposal} />
      <DraftYaml
        target={target}
        label={draft.label}
        proposal={proposal}
        onStale={onStale}
      />
    </div>
  );
}

/** One part of the draft, under a heading of its own. */
function Part(props: { title: string; children: ReactNode }) {
  return (
    <div>
      <Text as="h5" variant="body-small" weight="bold">
        {props.title}
      </Text>
      {props.children}
    </div>
  );
}

const list = { margin: 0, paddingLeft: 'var(--bui-space-5)' };
/** A cell of fixed words, which never break inside one as a long value may. */
const wordCell = { ...cell, overflowWrap: 'normal', whiteSpace: 'nowrap' } as const;
const item = { fontSize: 'var(--bui-font-size-2, 0.875rem)' };

function Hypothesis(props: { proposal: Proposal }) {
  const { hypothesis } = props.proposal;
  return (
    <Part title="Hypothesis">
      <Text as="p" variant="body-small">
        {hypothesis.statement}
      </Text>
      <Text as="p" variant="body-small">
        {hypothesis.expectedBehaviour}
      </Text>
      {[
        {
          name: 'Observations that would support it',
          observations: hypothesis.supportedBy,
        },
        {
          name: 'Observations that would contradict it',
          observations: hypothesis.contradictedBy,
        },
      ].map(({ name, observations }) => (
        <div key={name}>
          <Text as="p" variant="body-small" color="secondary">
            {name}
          </Text>
          <ul aria-label={name} style={list}>
            {observations.map(observation => (
              <li key={observation} style={item}>
                {observation}
              </li>
            ))}
          </ul>
        </div>
      ))}
    </Part>
  );
}

/** Each fact about the world, with its value, its source in words and what the source is. */
function Sources(props: { proposal: Proposal; firstIngestedAt: string }) {
  const { proposal, firstIngestedAt } = props;
  return (
    <Part title="Facts and their sources">
      <Text
        as="p"
        variant="body-small"
        color="secondary"
        data-testid="target-experiments-hints-age"
      >
        A declared fact is an annotation of the catalog, as old as the first
        ingest of this snapshot:{' '}
        <time dateTime={firstIngestedAt}>{firstIngestedAt}</time>. Check it before
        you use it.
      </Text>
      <table
        aria-label="Facts and their sources"
        style={{ borderCollapse: 'collapse' }}
      >
        <thead>
          <tr>
            {['Fact', 'Value', 'Source', 'Evidence'].map(name => (
              <th key={name} scope="col" style={cell}>
                {name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {proposal.resolution.map(entry => {
            const value = factValue(proposal, entry.field);
            return (
              <tr key={entry.field}>
                <th scope="row" style={{ ...cell, fontWeight: 'normal' }}>
                  {factName(proposal, entry.field)}
                </th>
                <td style={value === undefined ? wordCell : cell}>
                  {value === undefined ? NO_VALUE : <Id>{value}</Id>}
                </td>
                <td style={wordCell}>
                  <Badge size="small">{entry.source}</Badge>
                </td>
                <td style={cell}>
                  <EvidenceOf entry={entry} />
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </Part>
  );
}

/** What a rule read and what it says of it. The guess itself is not here: it is drawn apart. */
function EvidenceOf(props: { entry: ProposalResolutionEntry }) {
  const { rule, evidence } = props.entry;
  const { annotation, reasoning, pathCandidates } = evidence ?? {};
  return (
    <>
      {annotation && (
        <div>
          Annotation{' '}
          <Id>{`${annotation.key}: ${annotation.text}`}</Id>
        </div>
      )}
      {reasoning?.map(sentence => <div key={sentence}>{sentence}</div>)}
      {pathCandidates && pathCandidates.length > 0 && (
        <div>
          Declared path candidates: <Id>{pathCandidates.join(', ')}</Id>
        </div>
      )}
      {rule && (
        <div>
          Rule <Id>{rule}</Id>
        </div>
      )}
    </>
  );
}

/** The guesses, apart from the values and never among them. */
function Suggestions(props: { proposal: Proposal }) {
  const guessed = suggestions(props.proposal);
  if (guessed.length === 0) {
    return null;
  }
  return (
    <section
      aria-label="Suggestions, not values"
      style={{
        borderLeft: '4px dotted var(--bui-border-2, currentColor)',
        paddingLeft: 'var(--bui-space-3)',
      }}
    >
      <Part title="Suggestions, not values">
        {guessed.map(({ field, suggestion, evidence }) => (
          <div key={field}>
            <Text as="p" variant="body-small">
              {factName(props.proposal, field)}, inferred:{' '}
              {suggestion === undefined ? 'no suggestion' : <Id>{suggestion}</Id>}
            </Text>
            {evidence?.reasoning?.map(sentence => (
              <Text as="p" variant="body-small" key={sentence}>
                {sentence}
              </Text>
            ))}
          </div>
        ))}
        <Text as="p" variant="body-small">
          A suggestion blocks an export until a person checks it and writes a value.
        </Text>
      </Part>
    </section>
  );
}

function Blockers(props: { proposal: Proposal }) {
  const { proposal } = props;
  const blockers = exportBlockers(proposal);
  if (blockers.length === 0) {
    return null;
  }
  return (
    <Part title="What blocks an export">
      <ul aria-label="What blocks an export" style={list}>
        {blockers.map(({ field, source }) => (
          <li key={field} style={item}>
            {factName(proposal, field)} (<Id>{field}</Id>) is {source}:{' '}
            {source === 'inferred' && 'a suggestion is not a value, '}a person must
            supply it.
          </li>
        ))}
      </ul>
    </Part>
  );
}
