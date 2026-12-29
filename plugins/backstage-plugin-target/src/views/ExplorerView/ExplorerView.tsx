import { ReactRouterV6PageRouter } from '@backstage/frontend-adapter-react-router-v6';
import { useApi } from '@backstage/frontend-plugin-api';
import {
  Alert,
  CellText,
  Container,
  Flex,
  Table,
  Text,
  type ColumnConfig,
} from '@backstage/ui';
import { useCallback, useMemo } from 'react';
import { useSearchParams } from 'react-router-dom';
import {
  targetApiRef,
  type NeighborhoodResponse,
  type OverviewResponse,
} from '../../api';
import {
  displayName,
  GraphCanvas,
  LoadingState,
  ProblemState,
  SnapshotBanner,
} from '../../components';
import { toElements } from '../../components/GraphCanvas';
import { useRequest } from '../../hooks/useRequest';
import { EXPLORER_REF_PARAM, SNAPSHOT_PARAM } from '../../routes';

/**
 * The Topology Explorer. With an entity ref in its address it draws the neighbourhood the API
 * returns for that entity; without one it shows the overview aggregated by system and domain.
 * It never asks for, or draws, the whole catalog.
 */
export function ExplorerView() {
  return (
    <ReactRouterV6PageRouter>
      <ExplorerContent />
    </ReactRouterV6PageRouter>
  );
}

function ExplorerContent() {
  const [params, setParams] = useSearchParams();
  const entityRef = params.get(EXPLORER_REF_PARAM) || undefined;
  const snapshot = params.get(SNAPSHOT_PARAM) || undefined;
  // A snapshot the service no longer holds: start again on the one it serves.
  const reload = useCallback(
    () =>
      setParams(current => {
        const next = new URLSearchParams(current);
        next.delete(SNAPSHOT_PARAM);
        return next;
      }),
    [setParams],
  );

  return (
    <Container>
      <Flex direction="column" gap="4" data-testid="target-explorer-view">
        {entityRef ? (
          <NeighborhoodSection
            entityRef={entityRef}
            snapshot={snapshot}
            onReload={reload}
          />
        ) : (
          <OverviewSection snapshot={snapshot} onReload={reload} />
        )}
      </Flex>
    </Container>
  );
}

function NeighborhoodSection(props: {
  entityRef: string;
  snapshot?: string;
  onReload: () => void;
}) {
  const { entityRef, snapshot, onReload } = props;
  const api = useApi(targetApiRef);
  const request = useCallback(
    () => api.getNeighborhood({ ref: entityRef, snapshot }),
    [api, entityRef, snapshot],
  );
  const neighborhood = useRequest(request);

  if (neighborhood.status === 'loading') {
    return <LoadingState what="the neighborhood" />;
  }
  if (neighborhood.status === 'failed') {
    return (
      <ProblemState
        error={neighborhood.error}
        onRetry={neighborhood.retry}
        onReload={onReload}
      />
    );
  }
  return <Neighborhood entityRef={entityRef} response={neighborhood.value} />;
}

function Neighborhood(props: {
  entityRef: string;
  response: NeighborhoodResponse;
}) {
  const { entityRef, response } = props;
  const { nodes, edges, truncated, hiddenEdges, query } = response.data;
  const centre = nodes.find(node => node.ref === entityRef);
  const centreName = centre ? displayName(centre) : entityRef;
  const elements = useMemo(
    () => toElements(nodes, edges, entityRef),
    [nodes, edges, entityRef],
  );
  const withHidden = nodes.filter(node => node.hiddenNeighbors > 0).length;

  return (
    <>
      <SnapshotBanner provenance={response} />
      <Text as="h2" variant="title-small" data-testid="target-explorer-centre">
        Centred on {centreName}
      </Text>
      <Text as="p" variant="body-medium" data-testid="target-explorer-summary">
        {nodes.length} entities and {edges.length} declared dependency edges,
        to depth {query.depth}.
      </Text>
      {truncated && (
        <Alert
          status="warning"
          icon
          data-testid="target-explorer-partial"
          title="This neighborhood is partial"
          description={[
            'The canvas does not show everything the catalog declares around this entity.',
            withHidden > 0 &&
              `${withHidden} of the entities drawn have neighbors that are not shown, each with their count.`,
            hiddenEdges > 0 &&
              `${hiddenEdges} declared dependency edges between the entities drawn are left out.`,
          ]
            .filter(Boolean)
            .join(' ')}
        />
      )}
      <Text as="p" variant="body-small" color="secondary">
        Legend: an arrow goes from the entity that requires to the entity that
        is required. Ownership and containment are attributes, never arrows.
      </Text>
      <GraphCanvas
        elements={elements}
        label={`Declared dependency neighborhood of ${centreName}`}
      />
    </>
  );
}

function OverviewSection(props: { snapshot?: string; onReload: () => void }) {
  const { snapshot, onReload } = props;
  const api = useApi(targetApiRef);
  const request = useCallback(
    () => api.getOverview({ snapshot }),
    [api, snapshot],
  );
  const overview = useRequest(request);

  if (overview.status === 'loading') {
    return <LoadingState what="the overview" />;
  }
  if (overview.status === 'failed') {
    return (
      <ProblemState
        error={overview.error}
        onRetry={overview.retry}
        onReload={onReload}
      />
    );
  }
  return <Overview response={overview.value} />;
}

type GroupRow = { id: string; label: string; nodes: number };

const groupColumns = (heading: string): ColumnConfig<GroupRow>[] => [
  {
    id: 'group',
    label: heading,
    isRowHeader: true,
    cell: row => <CellText title={row.label} />,
  },
  {
    id: 'nodes',
    label: 'Entities',
    cell: row => <CellText title={String(row.nodes)} />,
  },
];

function Overview(props: { response: OverviewResponse }) {
  const { bySystem, byDomain } = props.response.data;
  const rows = (groups: typeof bySystem.groups): GroupRow[] =>
    groups.map(group => ({
      id: group.ref ?? '',
      label: group.label,
      nodes: group.nodes,
    }));

  return (
    <>
      <SnapshotBanner provenance={props.response} />
      <Text as="p" variant="body-medium" data-testid="target-explorer-empty">
        No entity is chosen. Open a target from the Targets view to draw its
        neighborhood; until then the catalog is shown aggregated, never entity
        by entity.
      </Text>
      <Table
        columnConfig={groupColumns('Declared system')}
        data={rows(bySystem.groups)}
        pagination={{ type: 'none' }}
      />
      <Table
        columnConfig={groupColumns('Declared domain')}
        data={rows(byDomain.groups)}
        pagination={{ type: 'none' }}
      />
    </>
  );
}
