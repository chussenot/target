import type { DependencyClass, Direction, LabelId } from '../../api';
import { displayName } from '../../components';
import { UPPER_BOUND } from '../../wording';
import type { DrawnNode, Partial, Side } from './canvas';

// The fixed words of the Topology Explorer. An arrow goes from the entity that requires to
// the entity that is required, and every sentence here says "requires" in that direction.

/** The dependency classes a neighbourhood can be asked for, in the order of the API. */
export const CLASSES: readonly { id: DependencyClass; label: string }[] = [
  { id: 'technical', label: 'Technical' },
  { id: 'infrastructure', label: 'Infrastructure' },
  { id: 'api-consumption', label: 'API consumption' },
  { id: 'api-provision', label: 'API provision' },
];

export const ALL_CLASSES: readonly DependencyClass[] = CLASSES.map(({ id }) => id);

/** The directions a neighbourhood can be expanded in, each said with "requires". */
export const DIRECTIONS: readonly { id: Direction; label: string }[] = [
  { id: 'both', label: 'Both: what requires it and what it requires' },
  { id: 'dependents', label: 'Dependents: what requires it' },
  { id: 'dependencies', label: 'Dependencies: what it requires' },
];

export const DEPTHS = [1, 2, 3] as const;

/**
 * The labels of the analysis as the interface writes them. The API gives these texts with
 * the targets (`labelCounts`); a node of a neighbourhood carries the ids only. A test holds
 * this list to the texts of the API.
 */
export const LABEL_TEXT: Record<LabelId, string> = {
  'cluster-coupling': 'Cluster coupling',
  'cycle-member': 'Cycle member',
  'fan-in-hub': 'Fan-in hub',
  'fan-out-hub': 'Fan-out hub',
  'potential-spof': 'Potential SPOF',
  'shared-api': 'Shared API',
  'shared-resource': 'Shared resource',
  'transit-point': 'Transit point',
};

/** The name a drawn entity is shown under. Catalog text: render it as text. */
export function nodeName(node: Pick<DrawnNode, 'name' | 'title'>): string {
  return displayName(node);
}

/** Where a drawn entity stands to the selected one, in words. */
export function sideText(side: Side | undefined, selectedName: string): string {
  switch (side) {
    case 'selected':
      return 'selected';
    case 'impact':
      return `requires ${selectedName} (impact side)`;
    case 'exposure':
      return `required by ${selectedName} (exposure side)`;
    case 'both':
      return `requires ${selectedName} and is required by it (a cycle of declared dependencies)`;
    case 'none':
      return 'no chain of the edges drawn joins it';
    default:
      return 'nothing is selected';
  }
}

/** What a drawn entity leaves out, in the words of every list of the plugin. */
export function hiddenText(hidden: number | undefined): string {
  if (hidden === undefined) {
    return 'not read yet';
  }
  return hidden > 0 ? `${hidden} more not shown` : 'none';
}

/** The sentences of the notice of a partial canvas. Each count is one the API gave. */
export function partialText(left: Partial): string[] {
  return [
    'The canvas does not show everything the catalog declares around these entities.',
    ...(left.nodesWithHidden > 0
      ? [
          `${left.nodesWithHidden} of the entities drawn have neighbors that are not shown: each says how many on its node ("+N not shown") and in the list below ("N more not shown"). Expand an entity to ask the API for its neighbors.`,
        ]
      : []),
    ...(left.unread > 0
      ? [
          `${left.unread} of the entities drawn were added by a path, by their ref alone: their neighbors were not read.`,
        ]
      : []),
    ...(left.hiddenEdges > 0
      ? [
          `Declared dependency edges between the entities drawn: ${left.hiddenEdges} more not shown. An answer of the API holds at most 500 elements.`,
        ]
      : []),
  ];
}

/**
 * The two sides of the selected entity, in words. Nothing is counted here: how far a failure
 * of an entity reaches is a figure of the analysis, read in its dossier.
 */
export function sidesSummary(selectedName: string): {
  impact: string;
  exposure: string;
  caveat: string;
} {
  return {
    impact: `Impact side, solid outline: the entities drawn that require ${selectedName}, directly or through chains of the edges drawn.`,
    exposure: `Exposure side, dashed outline: the entities drawn that ${selectedName} requires, directly or through chains of the edges drawn.`,
    caveat: `The canvas holds a neighborhood, not the catalog: the blast radius of an entity, an ${UPPER_BOUND}, is in its dossier.`,
  };
}

/** What the canvas means, item by item. The picture and this list are one legend. */
export const LEGEND: readonly { sign: string; meaning: string }[] = [
  {
    sign: 'A ▶ B',
    meaning:
      'An arrow goes from the entity that requires to the entity that is required: A requires B. Every edge says "requires" and its class.',
  },
  {
    sign: 'Top to bottom',
    meaning:
      'What is required is drawn below what requires it. A wide layer is folded into rows.',
  },
  {
    sign: 'Solid outline and solid arrows',
    meaning: 'Impact side: the entities that require the selected entity.',
  },
  {
    sign: 'Dashed outline and dashed arrows',
    meaning: 'Exposure side: the entities the selected entity requires.',
  },
  {
    sign: 'Rounded rectangle, hexagon, barrel',
    meaning: 'A Component, an API, a Resource. Each holds the name of its entity.',
  },
  { sign: 'Filled node, light text', meaning: 'The entity the canvas is centred on.' },
  {
    sign: '"+N not shown" under a name',
    meaning: 'The entity has N neighbors that are not drawn.',
  },
  {
    sign: '"(excluded type)" under a name, paler node',
    meaning:
      'An entity of an excluded type: declared dependency chains cross it, and it is never a target.',
  },
  {
    sign: 'Node without a name',
    meaning:
      'The canvas is zoomed out too far to write the name legibly: zoom in, or read the list below, which has every name.',
  },
  {
    sign: 'Box "System …", dashed box "Domain …"',
    meaning:
      'A declared system and the domain it declares, around their entities, on a canvas of up to 60 entities. Containment and ownership are attributes: neither is ever an arrow.',
  },
  {
    sign: 'Thick outline and thick arrows, the rest faded',
    meaning: 'The declared dependency path that was asked for.',
  },
];
