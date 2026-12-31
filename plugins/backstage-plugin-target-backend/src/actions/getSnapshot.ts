import { snapshot } from './parameters';
import { registerReadAction, type ReadActionServices } from './registerReadAction';

export function registerGetSnapshot(services: ReadActionServices): void {
  registerReadAction(services, {
    name: 'get-snapshot',
    title: 'Snapshot served by TARGET',
    description: [
      'Answers which snapshot of the software catalog TARGET analyses, how recent it is and how it was analysed. The place to start: the id it gives, passed as `snapshot` to the other actions, makes every call read one state of the catalog.',
      'Returns `snapshot`, with its `id`, when its content was first ingested and last seen, and the version of the tool that made it; `analysis`, with the component types excluded from the dependency graph and how many components that leaves out, the thresholds of the labels and the platform entities; and `data`, the stored snapshots with their counts of nodes and edges, where `served` marks the one that answers a call without `snapshot`.',
      'Does not say what the catalog holds, nor whether it is complete: everything TARGET reads is declared in the catalog, and what nobody declared is not there. The service can answer from the snapshot it serves and from the one it served before; the other stored ones are listed only.',
      'Use `get-coverage` for how complete the catalog is and what was excluded, and `list-targets` for the targets themselves.',
    ].join('\n\n'),
    parameters: z => z.object({ snapshot: snapshot(z) }),
    route: '/api/v1/snapshots',
    query: input => input,
  });
}
