import {
  createExternalRouteRef,
  createRouteRef,
} from '@backstage/frontend-plugin-api';

/** The plugin page: it shows the Targets view first. */
export const rootRouteRef = createRouteRef();
/** The Targets view. */
export const targetsRouteRef = createRouteRef();
/** The Topology Explorer. The entity it is centred on travels as the query parameter `ref`. */
export const explorerRouteRef = createRouteRef();

/**
 * The Catalog Graph page of Backstage, for free-form browsing of every relation. The
 * application binds it; without the Catalog Graph plugin there is no such page and no link.
 */
export const catalogGraphRouteRef = createExternalRouteRef({
  defaultTarget: 'catalog-graph.catalogGraph',
});
/** The page of one entity in the Backstage catalog. */
export const catalogEntityRouteRef = createExternalRouteRef({
  params: ['namespace', 'kind', 'name'],
  defaultTarget: 'catalog.catalogEntity',
});

/** The query parameter of the Targets view that names the target whose dossier is open. */
export const DOSSIER_REF_PARAM = 'ref';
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

/**
 * The address of the Targets view with the dossier of a target open. The view shows it on the
 * snapshot it is pinned to.
 */
export function dossierLocation(targetsPath: string, entityRef: string): string {
  const params = new URLSearchParams({ [DOSSIER_REF_PARAM]: entityRef });
  return `${targetsPath}?${params}`;
}

/**
 * The address of the Catalog Graph page rooted at one entity: the page reads its roots from
 * the repeated parameter `rootEntityRefs[]`.
 */
export function catalogGraphLocation(
  catalogGraphPath: string,
  entityRef: string,
): string {
  const params = new URLSearchParams();
  params.append('rootEntityRefs[]', entityRef);
  return `${catalogGraphPath}?${params}`;
}

/**
 * The kind, namespace and name of an entity ref, as the route of a catalog entity page takes
 * them. Nothing for a text that is not a full ref: no link is built from it.
 */
export function entityRouteParams(
  entityRef: string,
): { kind: string; namespace: string; name: string } | undefined {
  const parts = /^([a-z0-9]+):([a-z0-9._-]+)\/([a-z0-9._-]+)$/i.exec(entityRef);
  if (!parts) {
    return undefined;
  }
  const [, kind, namespace, name] = parts;
  return { kind: kind.toLowerCase(), namespace, name };
}
