import { edgeIds, entityRefs, listLimit, snapshot } from './parameters';
import { CATALOG_TEXT, CUT, DECLARED, shortened } from './readingRules';
import { cutLists } from './reduction';
import {
  registerReadAction,
  type ReadActionServices,
} from './registerReadAction';

/** The most removals of one call, both parameters together: the limit of the service. */
const MAX_REMOVALS = 50;

export function registerSimulateRemoval(services: ReadActionServices): void {
  registerReadAction(services, {
    name: 'simulate-removal',
    title: 'What changes in the declared graph without an entity or a dependency',
    description: [
      'Answers what changes, structurally, when components, APIs, resources or dependency edges are left out of the declared dependency graph. Nothing is removed anywhere and nothing is executed: it is a computation on the snapshot, which stays what it was.',
      'Returns in `data`: `query`; `removed`, what was left out; `impact`, the entities that no longer reach something they required, where `transitive` leaves the `direct` ones out, and `impact.count` counts both, by kind, system, domain and owner; `islands` and `cycles`, the groups that come apart; `blastRadius`, the count of each entity whose blast radius changes, before and after; `labels`, those gained and lost by the targets and the edges, among the ones `compared`; and `betweenness`, not computed here, which is why `transit-point` is not compared.',
      'It is not a forecast of an outage. Every count is an upper bound over declared dependencies: each of them is read as required, so `impact.count` is how many entities could be affected, not how many are. A label lost or gained says that the shape of the graph changed, not that anything became better or worse.',
      `${DECLARED} The catalog does not say whether the software would still work without what is left out.`,
      `Give \`remove\`, \`removeEdge\` or both, 1 to ${MAX_REMOVALS} removals in all, each named once. When the service is busy with other removals, the error gives the seconds to wait: wait, then call once more.`,
      `Each list is shortened to \`listLimit\` items, the first in the order of the service, which is not an order of importance. ${shortened('listLimit')} ${CUT}`,
      `Use \`get-dossier\` for why an entity stands out and what requires it now, and \`get-neighbourhood\` for the ids of the edges around it. ${CATALOG_TEXT}`,
    ].join('\n\n'),
    parameters: z =>
      z.object({
        remove: entityRefs(
          z,
          'remove',
          'The entities to leave out: components, APIs or resources of the snapshot.',
          MAX_REMOVALS,
        ),
        removeEdge: edgeIds(
          z,
          'removeEdge',
          MAX_REMOVALS,
          'The dependencies to leave out, their two ends staying. An edge of an entity in `remove` leaves with it and is refused here.',
        ),
        listLimit: listLimit(z),
        snapshot: snapshot(z),
      }),
    together: ({ remove = [], removeEdge = [] }) => {
      const removals = remove.length + removeEdge.length;
      return removals < 1 || removals > MAX_REMOVALS
        ? `Refine the call: \`remove\` and \`removeEdge\` hold 1 to ${MAX_REMOVALS} removals together.`
        : undefined;
    },
    route: '/api/v1/whatif',
    query: ({ remove, removeEdge, snapshot: id }) => ({
      remove,
      removeEdge,
      snapshot: id,
    }),
    limitedBy: 'listLimit',
    // The route gives every list of `data` whole, but the samples of the groups.
    reduce: (answer, limit, cut) => ({
      ...answer,
      data: cutLists(answer.data, limit, 'data', cut),
    }),
    command: 'target whatif --remove <ref> --format json',
  });
}
