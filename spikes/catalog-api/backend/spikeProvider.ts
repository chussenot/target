// Applies mutations dropped as JSON files into $SPIKE_CTL, so catalog changes are deterministic.
import { coreServices, createBackendModule } from '@backstage/backend-plugin-api';
import { catalogProcessingExtensionPoint } from '@backstage/plugin-catalog-node';
import { EntityProvider, EntityProviderConnection } from '@backstage/plugin-catalog-node';
import fs from 'node:fs';
import path from 'node:path';

const annotate = (entity: any) => ({
  ...entity,
  metadata: {
    ...entity.metadata,
    annotations: {
      'backstage.io/managed-by-location': 'url:https://spike.invalid/catalog',
      'backstage.io/managed-by-origin-location': 'url:https://spike.invalid/catalog',
      ...entity.metadata.annotations,
    },
  },
});

class SpikeProvider implements EntityProvider {
  getProviderName() {
    return 'spike';
  }
  async connect(connection: EntityProviderConnection) {
    const dir = process.env.SPIKE_CTL!;
    let busy = false;
    setInterval(async () => {
      if (busy) return;
      busy = true;
      for (const f of fs.readdirSync(dir).filter(n => n.endsWith('.json')).sort()) {
        const m = JSON.parse(fs.readFileSync(path.join(dir, f), 'utf8'));
        const wrap = (e: any) => ({ entity: annotate(e), locationKey: 'spike' });
        await connection.applyMutation(
          m.type === 'full'
            ? { type: 'full', entities: m.entities.map(wrap) }
            : { type: 'delta', added: (m.added ?? []).map(wrap), removed: (m.removed ?? []).map(wrap) },
        );
        fs.renameSync(path.join(dir, f), path.join(dir, `${f}.done`));
      }
      busy = false;
    }, 500).unref();
  }
}

export default createBackendModule({
  pluginId: 'catalog',
  moduleId: 'spike-provider',
  register(reg) {
    reg.registerInit({
      deps: { catalog: catalogProcessingExtensionPoint, logger: coreServices.logger },
      async init({ catalog }) {
        if (process.env.SPIKE_CTL) catalog.addEntityProvider(new SpikeProvider());
      },
    });
  },
});
