import { ReactRouterV6PageRouter } from '@backstage/frontend-adapter-react-router-v6';
import { useApi, useRouteRef } from '@backstage/frontend-plugin-api';
import { Button, Container, Flex, Link, Table, Text } from '@backstage/ui';
import { useCallback, useMemo } from 'react';
import { useSearchParams } from 'react-router-dom';
import { targetApiRef, type Target } from '../../api';
import { LoadingState, ProblemState, SnapshotBanner } from '../../components';
import {
  DOSSIER_REF_PARAM,
  dossierLocation,
  explorerRouteRef,
  targetsRouteRef,
} from '../../routes';
import { UPPER_BOUND } from '../../wording';
import { nextSort, parseSort, targetColumns, type Row } from './columns';
import { DossierPanel } from './DossierPanel';
import { activeFacets, facetOptions, NO_OPTIONS } from './facets';
import { TargetsFacets } from './TargetsFacets';
import { useTargetsList } from './useTargetsList';

/** The rows of one request. The API allows up to 500. */
const PAGE_SIZE = 50;

/**
 * The Targets view: the targets of one snapshot in a table, ranked and filtered by the API.
 * A column header asks the API for that order, a facet for that filter, and "Load more rows"
 * for the next page with the cursor of the last one. Nothing is ranked or scored here.
 *
 * The name of a target selects it: its entity ref goes into the address as `ref`, and the
 * dossier panel opens above the table, on the snapshot the table is pinned to.
 */
export function TargetsView(props: { pageSize?: number }) {
  return (
    <ReactRouterV6PageRouter>
      <TargetsContent pageSize={props.pageSize} />
    </ReactRouterV6PageRouter>
  );
}

function TargetsContent(props: { pageSize?: number }) {
  const api = useApi(targetApiRef);
  const explorerPath = useRouteRef(explorerRouteRef);
  const targetsPath = useRouteRef(targetsRouteRef);
  const list = useTargetsList(api, props.pageSize ?? PAGE_SIZE);
  const { first, rows, sort, facets } = list;
  const [params, setParams] = useSearchParams();
  const selected = params.get(DOSSIER_REF_PARAM) || undefined;
  const closeDossier = useCallback(
    () =>
      setParams(current => {
        const next = new URLSearchParams(current);
        next.delete(DOSSIER_REF_PARAM);
        return next;
      }),
    [setParams],
  );

  const columns = useMemo(
    () =>
      targetColumns(
        targetsPath
          ? (target: Target) => dossierLocation(targetsPath(), target.ref)
          : undefined,
      ),
    [targetsPath],
  );
  const data = useMemo<Row[]>(
    () => rows.map(target => ({ ...target, id: target.ref })),
    [rows],
  );
  const options = useMemo(
    () =>
      first
        ? facetOptions(first.data.facets, first.data.labelCounts)
        : NO_OPTIONS,
    [first],
  );
  const { dimension, descending } = parseSort(sort);
  const active = activeFacets(facets, options);

  return (
    <Container>
      <Flex direction="column" gap="4" data-testid="target-targets-view">
        {list.error && (
          <ProblemState
            error={list.error}
            onRetry={list.retry}
            onReload={list.reload}
          />
        )}
        {!list.error && !first && <LoadingState what="the targets" />}
        {!list.error && first && (
          <>
            <SnapshotBanner provenance={first} />
            <TargetsFacets
              facets={facets}
              options={options}
              onChange={list.setFacets}
            />
            <Text as="p" variant="body-small" data-testid="target-targets-count">
              {rows.length} of {first.data.matched} matching targets shown;
              the snapshot has {first.data.total}. Every value is read from
              declared dependencies, and a blast radius is an {UPPER_BOUND}.
              Select the name of a target to open its dossier.
            </Text>
            {selected && (
              <DossierPanel
                key={`${selected} ${first.snapshot.id}`}
                entityRef={selected}
                snapshot={first.snapshot.id}
                onClose={closeDossier}
                onStale={list.reload}
              />
            )}
            <Table
              columnConfig={columns}
              data={data}
              isStale={list.loading}
              pagination={{ type: 'none' }}
              sort={{
                descriptor: {
                  column: dimension,
                  direction: descending ? 'descending' : 'ascending',
                },
                onSortChange: descriptor =>
                  list.setSort(nextSort(sort, String(descriptor.column))),
              }}
              emptyState={
                <Text data-testid="target-targets-empty">
                  {active.length > 0
                    ? `No target matches the active facets: ${active
                        .map(value => value.text)
                        .join('; ')}.`
                    : 'This snapshot has no target.'}
                </Text>
              }
            />
            <Flex gap="4" align="center">
              {list.nextCursor && (
                <Button
                  variant="secondary"
                  isPending={list.loadingMore}
                  onPress={list.loadMore}
                >
                  Load more rows
                </Button>
              )}
              {explorerPath && (
                <Link href={explorerPath()}>Open the Topology Explorer</Link>
              )}
            </Flex>
          </>
        )}
      </Flex>
    </Container>
  );
}
