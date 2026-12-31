import { entityRef, snapshot } from './parameters';
import { DECLARED, NOT_EXCLUDED } from './readingRules';
import {
  registerReadAction,
  type ReadActionServices,
} from './registerReadAction';

const END = `a component whose type is not excluded, an API or a resource of the snapshot. A System, a Domain or any other kind is refused. ${NOT_EXCLUDED} A chain can still cross it.`;

export function registerFindPath(services: ReadActionServices): void {
  registerReadAction(services, {
    name: 'find-path',
    title: 'Declared path between two entities',
    description: [
      'Answers whether one entity requires another through declared dependencies, and by which chain.',
      'Returns in `data`: `found`; and, when it is true, `length`, `nodes`, the entities of one shortest chain from `from` to `to`, each requiring the next, and `edgeIds`. A failure would travel the other way, from `to` to `from`. The chain is always whole.',
      'When `found` is false, `from` does not require `to` through what is declared. That says nothing of the other direction: call again with the two exchanged. Nor does it say that the two are independent, since both can require a third.',
      `One chain is given, not every one, and the number of chains is not known from it. Whatever their number, each declared dependency is read as required. ${DECLARED}`,
      'Use `get-neighbourhood` for everything around one entity, `get-dossier` for the count of what requires it, and `list-targets` to find a ref.',
    ].join('\n\n'),
    parameters: z =>
      z.object({
        from: entityRef(z, 'from', `The entity that requires: ${END}`),
        to: entityRef(z, 'to', `The entity required: ${END}`),
        snapshot: snapshot(z),
      }),
    route: '/api/v1/graph/path',
    query: input => input,
  });
}
