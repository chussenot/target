import {
  ApiBlueprint,
  createFrontendPlugin,
  discoveryApiRef,
  fetchApiRef,
  PageBlueprint,
  SubPageBlueprint,
} from '@backstage/frontend-plugin-api';
import { RiCrosshair2Line } from '@remixicon/react';
import { targetApiRef, TargetClient } from './api';
import {
  catalogEntityRouteRef,
  catalogGraphRouteRef,
  explorerRouteRef,
  rootRouteRef,
  targetsRouteRef,
} from './routes';

/** The TARGET API through the Backstage proxy: discovery for the address, fetch for the credentials. */
const targetApi = ApiBlueprint.make({
  params: defineParams =>
    defineParams({
      api: targetApiRef,
      deps: { discoveryApi: discoveryApiRef, fetchApi: fetchApiRef },
      factory: ({ discoveryApi, fetchApi }) =>
        new TargetClient({ discoveryApi, fetchApi }),
    }),
});

/**
 * The one page of the plugin, and so its one navigation entry. It has no content of its own:
 * it opens its first sub-page, the Targets view.
 */
const targetPage = PageBlueprint.make({
  params: {
    path: '/target',
    title: 'TARGET',
    icon: <RiCrosshair2Line />,
    routeRef: rootRouteRef,
  },
});

const targetsSubPage = SubPageBlueprint.make({
  name: 'targets',
  attachTo: { id: 'page:target', input: 'pages' },
  params: {
    path: 'targets',
    title: 'Targets',
    routeRef: targetsRouteRef,
    loader: () => import('./views/TargetsView').then(m => <m.TargetsView />),
  },
});

const explorerSubPage = SubPageBlueprint.make({
  name: 'explorer',
  attachTo: { id: 'page:target', input: 'pages' },
  params: {
    path: 'explorer',
    title: 'Topology Explorer',
    routeRef: explorerRouteRef,
    loader: () => import('./views/ExplorerView').then(m => <m.ExplorerView />),
  },
});

export const targetPlugin = createFrontendPlugin({
  pluginId: 'target',
  title: 'TARGET',
  icon: <RiCrosshair2Line />,
  info: { packageJson: () => import('../package.json') },
  extensions: [targetApi, targetPage, targetsSubPage, explorerSubPage],
  routes: {
    root: rootRouteRef,
    targets: targetsRouteRef,
    explorer: explorerRouteRef,
  },
  externalRoutes: {
    catalogGraph: catalogGraphRouteRef,
    catalogEntity: catalogEntityRouteRef,
  },
});
