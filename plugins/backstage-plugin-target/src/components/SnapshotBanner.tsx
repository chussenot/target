import { Flex, Text } from '@backstage/ui';
import type { Provenance } from '../api';

/**
 * Which snapshot a view is computed from: its id, its ingestion time, and the component
 * types left out of the dependency projection with their counts. Every view shows it.
 */
export function SnapshotBanner(props: { provenance: Provenance }) {
  const { snapshot, analysis } = props.provenance;
  const excluded = analysis.excludedTypes.map(type => ({
    type,
    count: analysis.excludedCounts[type] ?? 0,
  }));

  return (
    <Flex
      direction="column"
      gap="1"
      role="region"
      aria-label="Snapshot"
      data-testid="target-snapshot"
    >
      <Text as="p" variant="body-small" color="secondary">
        Snapshot{' '}
        {/* 64 characters without a space: it breaks where the page is narrow. */}
        <code
          data-testid="target-snapshot-id"
          style={{ overflowWrap: 'anywhere' }}
        >
          {snapshot.id}
        </code>
        , ingested{' '}
        <time dateTime={snapshot.firstIngestedAt}>{snapshot.firstIngestedAt}</time>
        . Everything shown is computed from the dependencies the catalog
        declared at that time.
      </Text>
      <Text
        as="p"
        variant="body-small"
        color="secondary"
        data-testid="target-excluded"
      >
        {excluded.length === 0
          ? 'No component type is excluded from the dependency projection.'
          : `Excluded from the dependency projection: ${excluded
              .map(({ type, count }) => `${type} components (${count})`)
              .join(', ')}.`}
      </Text>
    </Flex>
  );
}
