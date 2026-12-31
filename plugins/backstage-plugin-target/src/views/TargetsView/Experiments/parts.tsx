import { Text } from '@backstage/ui';
import { useId, type CSSProperties, type ReactNode } from 'react';
import type { TargetApiError } from '../../../api';
import { ProblemState } from '../../../components';
import { cell } from '../DossierPanel/parts';

// The small pieces the blocks of the experiments section are made of.

export const list = { margin: 0, paddingLeft: 'var(--bui-space-5)' };
export const item = { fontSize: 'var(--bui-font-size-2, 0.875rem)' };
/** A cell of fixed words, which never break inside one as a long value may. */
export const wordCell = {
  ...cell,
  overflowWrap: 'normal',
  whiteSpace: 'nowrap',
} as const;

/** One part of a block, under a heading of its own. */
export function Part(props: { title: string; as?: 'h5' | 'h6'; children: ReactNode }) {
  return (
    <div>
      <Text as={props.as ?? 'h5'} variant="body-small" weight="bold">
        {props.title}
      </Text>
      {props.children}
    </div>
  );
}

/** The borders of the blocks: what a block is, is said by its heading and seen by its line. */
const LINES = {
  proposal: { border: '1px solid var(--bui-border-2, currentColor)' },
  package: { border: '3px double var(--bui-border-2, currentColor)' },
  result: {
    border: '1px solid var(--bui-border-1, currentColor)',
    borderLeft: '6px solid var(--bui-border-2, currentColor)',
  },
} satisfies Record<string, CSSProperties>;

/** A proposal, a package or a result: a block of its own, named by its heading. */
export function Block(props: {
  kind: keyof typeof LINES;
  title: string;
  children: ReactNode;
}) {
  const heading = useId();
  return (
    <div
      role="group"
      aria-labelledby={heading}
      style={{
        display: 'flex',
        flexDirection: 'column',
        gap: 'var(--bui-space-3)',
        borderRadius: 'var(--bui-radius-2, 4px)',
        padding: 'var(--bui-space-3)',
        ...LINES[props.kind],
      }}
    >
      <Text
        as="h5"
        variant="body-medium"
        weight="bold"
        id={heading}
        style={{ overflowWrap: 'anywhere' }}
      >
        {props.title}
      </Text>
      {props.children}
    </div>
  );
}

/** Sentences, one item each. */
export function Sentences(props: { label: string; sentences: readonly string[] }) {
  return (
    <ul aria-label={props.label} style={{ ...list, overflowWrap: 'anywhere' }}>
      {props.sentences.map((sentence, index) => (
        <li key={`${index} ${sentence}`} style={item}>
          {sentence}
        </li>
      ))}
    </ul>
  );
}

/** A text of the API or of a file, whole and as characters. */
export function Source(props: { label: string; children: string }) {
  return (
    <pre
      aria-label={props.label}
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
      {props.children}
    </pre>
  );
}

/** The problem type of a path the service does not have. */
const ROUTE_NOT_FOUND = 'urn:target:problem:route-not-found';

/**
 * What is shown when no answer came. A service older than the plugin has no such route: that
 * is said in words, as the rest of the panel is whole. Anything else is an error.
 */
export function NoAnswer(props: {
  error: TargetApiError;
  onRetry: () => void;
  onStale: () => void;
  /** What a service without the route does not give. */
  absent: string;
  testId?: string;
}) {
  const { error, onRetry, onStale, absent, testId } = props;
  if (error.problemType === ROUTE_NOT_FOUND) {
    return (
      <Text as="p" variant="body-small" data-testid={testId}>
        {absent}
      </Text>
    );
  }
  return <ProblemState error={error} onRetry={onRetry} onReload={onStale} />;
}
