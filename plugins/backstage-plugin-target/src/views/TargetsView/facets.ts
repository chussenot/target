import type {
  LabelCount,
  LabelId,
  TargetsFacets,
  TargetsFacetValue,
  TargetsRequest,
} from '../../api';

/** The facets of the Targets view, each the list of the values chosen. Empty: no filter. */
export type Facets = {
  kind: string[];
  system: string[];
  domain: string[];
  owner: string[];
  label: LabelId[];
};

export type FacetName = keyof Facets;

/** The facets in the order they are shown, with their names in the interface. */
export const FACETS: readonly { name: FacetName; title: string }[] = [
  { name: 'kind', title: 'Kind' },
  { name: 'system', title: 'System' },
  { name: 'domain', title: 'Domain' },
  { name: 'owner', title: 'Owner' },
  { name: 'label', title: 'Label' },
];

export const NO_FACETS: Facets = {
  kind: [],
  system: [],
  domain: [],
  owner: [],
  label: [],
};

/**
 * One value a facet offers. `text` names it; `label` adds the number of targets of the
 * whole snapshot that have it, which no other facet changes.
 */
export type FacetOption = { id: string; text: string; label: string };
export type FacetOptions = Record<FacetName, FacetOption[]>;

export const NO_OPTIONS: FacetOptions = {
  kind: [],
  system: [],
  domain: [],
  owner: [],
  label: [],
};

/** What the counts beside the values are, said once under the facets. */
export const FACET_COUNTS_NOTE =
  'The number beside a value counts the targets of the whole snapshot that have it, whatever the other facets.';

/** The kinds a target can have, as the interface writes them. */
const KINDS: Record<string, string> = {
  component: 'Component',
  api: 'API',
  resource: 'Resource',
};

const offered = (
  values: readonly TargetsFacetValue[],
  text: (value: string) => string,
): FacetOption[] =>
  values.map(({ value, count }) => ({
    id: value,
    text: text(value),
    label: `${text(value)} (${count})`,
  }));

/**
 * The values each facet offers: the ones the targets answer itself gives in `data.facets`,
 * in its order, with its counts. A system, a domain or an owner is an entity ref, shown as
 * text; a label has the display text the API gives it.
 */
export function facetOptions(
  facets: TargetsFacets,
  labels: readonly LabelCount[],
): FacetOptions {
  const ref = (value: string) => value;
  return {
    kind: offered(facets.kind, kind => KINDS[kind] ?? kind),
    system: offered(facets.system, ref),
    domain: offered(facets.domain, ref),
    owner: offered(facets.owner, ref),
    label: offered(
      facets.label,
      id => labels.find(label => label.id === id)?.displayText ?? id,
    ),
  };
}

/** The filters of a targets request for these facets. */
export function facetQuery(
  facets: Facets,
): Pick<TargetsRequest, 'kind' | 'system' | 'domain' | 'owner' | 'label'> {
  return {
    kind: facets.kind,
    system: facets.system,
    domain: facets.domain,
    owner: facets.owner,
    label: facets.label,
  };
}

/** The facets with a value chosen, as text: `Kind: Resource`. One entry per value. */
export function activeFacets(
  facets: Facets,
  options: FacetOptions,
): { name: FacetName; id: string; text: string }[] {
  return FACETS.flatMap(({ name, title }) =>
    (facets[name] as string[]).map(id => ({
      name,
      id,
      text: `${title}: ${
        options[name].find(option => option.id === id)?.text ?? id
      }`,
    })),
  );
}
