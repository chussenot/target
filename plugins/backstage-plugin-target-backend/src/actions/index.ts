import { registerFindPath } from './findPath';
import { registerGetCoverage } from './getCoverage';
import { registerGetDossier } from './getDossier';
import { registerGetNeighbourhood } from './getNeighbourhood';
import { registerGetProposal } from './getProposal';
import { registerGetSnapshot } from './getSnapshot';
import { registerListProposals } from './listProposals';
import { registerListResults } from './listResults';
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
  registerListProposals(services);
  registerGetProposal(services);
  registerListResults(services);
}
