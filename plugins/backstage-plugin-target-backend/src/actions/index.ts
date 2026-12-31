import { registerGetSnapshot } from './getSnapshot';
import type { ReadActionServices } from './registerReadAction';

/** Every action of the plugin. */
export function registerActions(services: ReadActionServices): void {
  registerGetSnapshot(services);
}
