import { registerGetCoverage } from './getCoverage';
import { registerGetDossier } from './getDossier';
import { registerGetSnapshot } from './getSnapshot';
import { registerListTargets } from './listTargets';
import type { ReadActionServices } from './registerReadAction';

/** Every action of the plugin. */
export function registerActions(services: ReadActionServices): void {
  registerGetSnapshot(services);
  registerGetCoverage(services);
  registerListTargets(services);
  registerGetDossier(services);
}
