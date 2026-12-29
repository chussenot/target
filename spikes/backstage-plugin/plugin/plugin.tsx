import { createFrontendPlugin, PageBlueprint } from '@backstage/frontend-plugin-api';
import { RiCrosshairLine } from '@remixicon/react';
import { rootRouteRef } from './routes';

// No NavItemBlueprint: the sidebar entry comes from the page's title and icon.
const page = PageBlueprint.make({
  params: {
    path: '/target',
    routeRef: rootRouteRef,
    loader: () => import('./TargetsPage').then(m => <m.TargetsPage />),
  },
});

export const targetPlugin = createFrontendPlugin({
  pluginId: 'target',
  title: 'TARGET',
  icon: <RiCrosshairLine />,
  info: { packageJson: () => import('../package.json') },
  extensions: [page],
  routes: { root: rootRouteRef },
});
