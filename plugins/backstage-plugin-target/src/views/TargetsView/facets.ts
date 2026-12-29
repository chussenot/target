import type {
  CoverageResponse,
  LabelCount,
  LabelId,
  OverviewResponse,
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

export type FacetOption = { id: string; label: string };
export type FacetOptions = Record<FacetName, FacetOption[]>;

/** The kinds a target can have: the `kind` parameter of the API accepts these three. */
const KINDS: FacetOption[] = [
  { id: 'component', label: 'Component' },
  { id: 'api', label: 'API' },
  { id: 'resource', label: 'Resource' },
];

const declared = (refs: readonly (string | null)[]): FacetOption[] =>
  refs
    .filter((ref): ref is string => ref !== null)
    .map(ref => ({ id: ref, label: ref }));

/**
 * The values each facet offers, all read from the API on the snapshot of the view: systems
 * and domains from the overview, owners from the coverage report, labels from the targets
 * answer itself. A value is an entity ref or an identifier, shown as text.
 */
export function facetOptions(
  labels: readonly LabelCount[],
  overview?: OverviewResponse,
  coverage?: CoverageResponse,
): FacetOptions {
  return {
    kind: KINDS,
    system: declared(overview?.data.bySystem.groups.map(group => group.ref) ?? []),
    domain: declared(overview?.data.byDomain.groups.map(group => group.ref) ?? []),
    owner: declared(coverage?.data.breakdown.byOwner.map(group => group.ref) ?? []),
    label: labels.map(label => ({ id: label.id, label: label.displayText })),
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
        options[name].find(option => option.id === id)?.label ?? id
      }`,
    })),
  );
}
