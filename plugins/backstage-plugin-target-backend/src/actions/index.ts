import { registerGetCoverage } from './getCoverage';
import { registerGetSnapshot } from './getSnapshot';
import { registerListTargets } from './listTargets';
import type { ReadActionServices } from './registerReadAction';

/** Every action of the plugin. */
export function registerActions(services: ReadActionServices): void {
  registerGetSnapshot(services);
  registerGetCoverage(services);
  registerListTargets(services);
}
