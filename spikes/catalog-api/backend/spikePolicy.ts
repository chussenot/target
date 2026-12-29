// Policy for user principals. Service principals (static tokens) never reach it.
import { createBackendModule } from '@backstage/backend-plugin-api';
import { AuthorizeResult, isResourcePermission } from '@backstage/plugin-permission-common';
import { policyExtensionPoint } from '@backstage/plugin-permission-node/alpha';
import {
  catalogConditions,
  createCatalogConditionalDecision,
} from '@backstage/plugin-catalog-backend/alpha';

export default createBackendModule({
  pluginId: 'permission',
  moduleId: 'spike-policy',
  register(reg) {
    reg.registerInit({
      deps: { policy: policyExtensionPoint },
      async init({ policy }) {
        policy.setPolicy({
          async handle(request) {
            if (isResourcePermission(request.permission, 'catalog-entity')) {
              return createCatalogConditionalDecision(
                request.permission,
                catalogConditions.isEntityKind({ kinds: ['Component'] }),
              );
            }
            return { result: AuthorizeResult.ALLOW };
          },
        });
      },
    });
  },
});
