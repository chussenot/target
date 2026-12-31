import {
  coreServices,
  createBackendPlugin,
} from '@backstage/backend-plugin-api';
import { actionsRegistryServiceRef } from '@backstage/backend-plugin-api/alpha';
import { registerActions } from './actions';
import { createTargetClient } from './client';
import { readTargetConfig } from './config';

/**
 * The backend plugin `target`: read-only actions over the TARGET service, which the MCP Actions
 * backend of the instance serves to agents. It has no route of its own (ADR 0029).
 */
export const targetPlugin = createBackendPlugin({
  pluginId: 'target',
  register(env) {
    env.registerInit({
      deps: {
        config: coreServices.rootConfig,
        permissions: coreServices.permissions,
        registry: actionsRegistryServiceRef,
      },
      async init({ config, permissions, registry }) {
        const client = createTargetClient(readTargetConfig(config));
        registerActions({ registry, permissions, client });
      },
    });
  },
});
