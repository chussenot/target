import { createRouteRef } from '@backstage/frontend-plugin-api';

/** The plugin page: it shows the Targets view first. */
export const rootRouteRef = createRouteRef();
/** The Targets view. */
export const targetsRouteRef = createRouteRef();
/** The Topology Explorer. The entity it is centred on travels as the query parameter `ref`. */
export const explorerRouteRef = createRouteRef();

/** The query parameter of the Topology Explorer that names the entity to centre on. */
export const EXPLORER_REF_PARAM = 'ref';
/** The query parameter that pins a view to the snapshot another view was computed from. */
export const SNAPSHOT_PARAM = 'snapshot';

/**
 * The address of the Topology Explorer centred on an entity of a snapshot. Entity refs hold
 * `:` and `/`: they travel as a query parameter, never as a path segment.
 */
export function explorerLocation(
  explorerPath: string,
  entityRef: string,
  snapshotId: string,
): string {
  const params = new URLSearchParams({
    [EXPLORER_REF_PARAM]: entityRef,
    [SNAPSHOT_PARAM]: snapshotId,
  });
  return `${explorerPath}?${params}`;
}
