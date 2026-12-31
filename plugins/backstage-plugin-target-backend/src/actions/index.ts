import { registerFindPath } from './findPath';
import { registerGetCoverage } from './getCoverage';
import { registerGetDossier } from './getDossier';
import { registerGetNeighbourhood } from './getNeighbourhood';
import { registerGetSnapshot } from './getSnapshot';
import { registerListTargets } from './listTargets';
import type { ReadActionServices } from './registerReadAction';
import { registerSimulateRemoval } from './simulateRemoval';

/** Every action of the plugin. */
export function registerActions(services: ReadActionServices): void {
  registerGetSnapshot(services);
  registerGetCoverage(services);
  registerListTargets(services);
  registerGetDossier(services);
  registerGetNeighbourhood(services);
  registerFindPath(services);
  registerSimulateRemoval(services);
}
