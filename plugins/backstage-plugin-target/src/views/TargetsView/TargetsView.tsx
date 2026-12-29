import { useApi, useRouteRef } from '@backstage/frontend-plugin-api';
import {
  CellText,
  Container,
  Flex,
  Link,
  Table,
  type ColumnConfig,
} from '@backstage/ui';
import { useCallback, useMemo } from 'react';
import { targetApiRef, type Target } from '../../api';
import {
  displayName,
  LoadingState,
  ProblemState,
  SnapshotBanner,
} from '../../components';
import { useRequest } from '../../hooks/useRequest';
import { explorerLocation, explorerRouteRef } from '../../routes';
import { UPPER_BOUND } from '../../wording';

type Row = Target & { id: string };

/** The Targets view: the targets of one snapshot, as the API ranks them. */
export function TargetsView() {
  const api = useApi(targetApiRef);
  const explorerPath = useRouteRef(explorerRouteRef);
  const request = useCallback(() => api.listTargets({ limit: 50 }), [api]);
  const targets = useRequest(request);

  const snapshotId =
    targets.status === 'ready' ? targets.value.snapshot.id : undefined;
  const columns = useMemo<ColumnConfig<Row>[]>(
    () => [
      {
        id: 'name',
        label: 'Name',
        isRowHeader: true,
        cell: row =>
          explorerPath && snapshotId ? (
            <CellText
              title={displayName(row)}
              href={explorerLocation(explorerPath(), row.ref, snapshotId)}
            />
          ) : (
            <CellText title={displayName(row)} />
          ),
      },
      {
        id: 'kind',
        label: 'Kind',
        cell: row => <CellText title={row.kind} />,
      },
      {
        id: 'blast-radius',
        label: 'Blast radius',
        cell: row => (
          <CellText
            title={String(row.blastRadius.count)}
            description={UPPER_BOUND}
          />
        ),
      },
    ],
    [explorerPath, snapshotId],
  );

  return (
    <Container>
      <Flex direction="column" gap="4" data-testid="target-targets-view">
        {targets.status === 'loading' && <LoadingState what="the targets" />}
        {targets.status === 'failed' && (
          <ProblemState error={targets.error} onRetry={targets.retry} />
        )}
        {targets.status === 'ready' && (
          <>
            <SnapshotBanner provenance={targets.value} />
            <Table
              columnConfig={columns}
              data={targets.value.data.targets.map(target => ({
                ...target,
                id: target.ref,
              }))}
              pagination={{ type: 'none' }}
              emptyState="This snapshot declares no target."
            />
            {explorerPath && (
              <Link href={explorerPath()}>Open the Topology Explorer</Link>
            )}
          </>
        )}
      </Flex>
    </Container>
  );
}
