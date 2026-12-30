import { ReactRouterV6PageRouter } from '@backstage/frontend-adapter-react-router-v6';
import { useApi } from '@backstage/frontend-plugin-api';
import { Alert, Container, Flex, Text } from '@backstage/ui';
import { useCallback, useMemo, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import { targetApiRef } from '../../api';
import {
  GraphCanvas,
  LoadingState,
  ProblemState,
  SnapshotBanner,
} from '../../components';
import { toElements } from '../../components/GraphCanvas';
import { useRequest } from '../../hooks/useRequest';
import { EXPLORER_REF_PARAM, SNAPSHOT_PARAM } from '../../routes';
import { elementCount, partial, sides as sidesOf } from './canvas';
import { decorationsOf } from './decorations';
import { EntitySearch } from './EntitySearch';
import { ExplorerControls } from './ExplorerControls';
import { nodeName, partialText } from './explorerText';
import { Legend } from './Legend';
import { NeighborhoodText } from './NeighborhoodText';
import { NodeDetails } from './NodeDetails';
import { Overview } from './Overview';
import { PathSection } from './PathSection';
import { useEntitySearch, useExplorer } from './useExplorer';

/** Above this many entities the canvas is given more room. */
const LARGE_CANVAS = 60;

/**
 * The Topology Explorer. With an entity ref in its address it draws the neighbourhood the API
 * returns for that entity; without one it shows the search field and the overview aggregated
 * by system and domain. It never asks for, or draws, the whole catalog.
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
  const forgetSnapshot = useCallback(
    () =>
      setParams(current => {
        const next = new URLSearchParams(current);
        next.delete(SNAPSHOT_PARAM);
        return next;
      }),
    [setParams],
  );
  /** Centres the explorer on an entity, on the snapshot everything shown is from. */
  const centreOn = useCallback(
    (ref: string, pinned: string | undefined) =>
      setParams(
        new URLSearchParams({
          [EXPLORER_REF_PARAM]: ref,
          ...(pinned ? { [SNAPSHOT_PARAM]: pinned } : {}),
        }),
      ),
    [setParams],
  );

  return (
    <Container>
      <Flex direction="column" gap="4" data-testid="target-explorer-view">
        {entityRef ? (
          <NeighborhoodSection
            entityRef={entityRef}
            snapshot={snapshot}
            onForgetSnapshot={forgetSnapshot}
            onCentre={centreOn}
          />
        ) : (
          <OverviewSection
            snapshot={snapshot}
            onForgetSnapshot={forgetSnapshot}
            onCentre={centreOn}
          />
        )}
      </Flex>
    </Container>
  );
}

function NeighborhoodSection(props: {
  entityRef: string;
  snapshot?: string;
  onForgetSnapshot: () => void;
  onCentre: (ref: string, snapshot: string | undefined) => void;
}) {
  const { entityRef, onForgetSnapshot, onCentre } = props;
  const api = useApi(targetApiRef);
  const explorer = useExplorer(api, entityRef, props.snapshot);
  const search = useEntitySearch(api, explorer.snapshot);
  const [grouped, setGrouped] = useState(true);
  const { view, selected, path } = explorer;
  const reloadExplorer = explorer.reload;
  const reload = useCallback(() => {
    reloadExplorer();
    onForgetSnapshot();
  }, [reloadExplorer, onForgetSnapshot]);

  const canvas = view.status === 'ready' ? view.canvas : undefined;
  const centre = view.status === 'ready' ? view.centre : undefined;
  // The elements change with what is drawn and with grouping, never with the selection:
  // selecting an entity must not lay the graph out again.
  const elements = useMemo(
    () => (canvas ? toElements(canvas.nodes, canvas.edges, centre, { grouped }) : []),
    [canvas, centre, grouped],
  );
  const sides = useMemo(
    () => (canvas ? sidesOf(canvas, selected) : new Map()),
    [canvas, selected],
  );
  const decorations = useMemo(
    () => (canvas ? decorationsOf(canvas, sides, path.result) : new Map()),
    [canvas, sides, path.result],
  );

  const controls = (
    <ExplorerControls
      settings={explorer.settings}
      onSettings={explorer.setSettings}
      grouped={grouped}
      onGrouped={setGrouped}
      entities={canvas?.nodes.length}
    />
  );

  if (view.status === 'loading') {
    return <LoadingState what="the neighborhood" />;
  }
  if (view.status === 'failed') {
    return (
      <ProblemState error={view.error} onRetry={explorer.retry} onReload={reload} />
    );
  }
  if (view.status === 'no-classes') {
    return (
      <>
        {controls}
        <Alert
          status="info"
          icon
          data-testid="target-explorer-no-classes"
          title="No relation class is chosen"
          description="Choose at least one class of declared dependencies: nothing was asked of the API and nothing is drawn."
        />
      </>
    );
  }

  const nameOf = (ref: string) => {
    const node = view.canvas.nodes.find(candidate => candidate.ref === ref);
    return node ? nodeName(node) : ref;
  };
  const centreName = nameOf(view.centre);
  const selectedNode = view.canvas.nodes.find(node => node.ref === selected);
  const left = partial(view.canvas);

  return (
    <>
      <SnapshotBanner provenance={view.provenance} />
      <Text as="h2" variant="title-small" data-testid="target-explorer-centre">
        Centred on {centreName}
      </Text>
      <EntitySearch
        state={search.state}
        onSearch={search.search}
        onChoose={ref => onCentre(ref, explorer.snapshot)}
        onPathEnd={explorer.setPathEnd}
        onReload={reload}
      />
      {controls}
      <Text as="p" variant="body-medium" data-testid="target-explorer-summary">
        {view.canvas.nodes.length} entities and {view.canvas.edges.length}{' '}
        declared dependency edges drawn: {elementCount(view.canvas)} elements,
        all returned by the API for this snapshot.
      </Text>
      {left && (
        <Alert
          status="warning"
          icon
          data-testid="target-explorer-partial"
          title="This neighborhood is partial"
          description={partialText(left).join(' ')}
        />
      )}
      <GraphCanvas
        elements={elements}
        decorations={decorations}
        onSelect={explorer.select}
        height={view.canvas.nodes.length > LARGE_CANVAS ? 760 : 520}
        label={`Declared dependency neighborhood of ${centreName}: ${view.canvas.nodes.length} entities and ${view.canvas.edges.length} declared dependency edges, listed as text below`}
      />
      {selectedNode && (
        <NodeDetails
          node={selectedNode}
          isCentre={selectedNode.ref === view.centre}
          expansion={explorer.expansion}
          onExpand={() => explorer.expand(selectedNode.ref)}
          onCentre={() => onCentre(selectedNode.ref, explorer.snapshot)}
          onPathEnd={end => explorer.setPathEnd(end, selectedNode.ref)}
          onReload={reload}
        />
      )}
      {/* Under the picture and what was selected in it: above, its eleven lines pushed the
          canvas out of the first screen. */}
      <Legend />
      <PathSection
        path={path}
        request={explorer.pathRequest}
        nameOf={nameOf}
        onFind={explorer.findPath}
        onClear={explorer.clearPath}
        onReload={reload}
      />
      <NeighborhoodText
        canvas={view.canvas}
        centre={view.centre}
        selected={selected}
        sides={sides}
        path={path.result}
        onSelect={explorer.select}
      />
    </>
  );
}

function OverviewSection(props: {
  snapshot?: string;
  onForgetSnapshot: () => void;
  onCentre: (ref: string, snapshot: string | undefined) => void;
}) {
  const { snapshot, onForgetSnapshot, onCentre } = props;
  const api = useApi(targetApiRef);
  const request = useCallback(
    () => api.getOverview({ snapshot }),
    [api, snapshot],
  );
  const overview = useRequest(request);
  // The search is asked of the snapshot the overview was answered from.
  const pinned =
    overview.status === 'ready' ? overview.value.snapshot.id : snapshot;
  const search = useEntitySearch(api, pinned);

  if (overview.status === 'loading') {
    return <LoadingState what="the overview" />;
  }
  if (overview.status === 'failed') {
    return (
      <ProblemState
        error={overview.error}
        onRetry={overview.retry}
        onReload={onForgetSnapshot}
      />
    );
  }
  return (
    <>
      <SnapshotBanner provenance={overview.value} />
      <Text as="p" variant="body-medium" data-testid="target-explorer-empty">
        No entity is chosen. Find one by name, or open a target from the Targets
        view, to draw its neighborhood; until then the catalog is shown
        aggregated, never entity by entity.
      </Text>
      <EntitySearch
        state={search.state}
        onSearch={search.search}
        onChoose={ref => onCentre(ref, pinned)}
        onReload={onForgetSnapshot}
      />
      <Overview response={overview.value} />
    </>
  );
}
