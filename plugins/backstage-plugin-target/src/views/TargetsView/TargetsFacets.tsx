import { Button, Flex, Select, Tag, TagGroup, Text } from '@backstage/ui';
import {
  activeFacets,
  FACET_COUNTS_NOTE,
  FACETS,
  NO_FACETS,
  type FacetName,
  type FacetOptions,
  type Facets,
} from './facets';

/**
 * The facets of the Targets view: one list of values per facet, the active values in words,
 * and one control that clears them. Choosing a value changes the request, never a row.
 */
export function TargetsFacets(props: {
  facets: Facets;
  options: FacetOptions;
  onChange: (facets: Facets) => void;
}) {
  const { facets, options, onChange } = props;
  const active = activeFacets(facets, options);
  const set = (name: FacetName, values: string[]) =>
    onChange({ ...facets, [name]: values });

  return (
    <Flex direction="column" gap="2" data-testid="target-facets">
      <Flex gap="3" align="end" style={{ flexWrap: 'wrap' }}>
        {FACETS.map(({ name, title }) => (
          <div key={name} style={{ minWidth: 180, flex: '1 1 180px' }}>
            <Select
              label={title}
              size="small"
              selectionMode="multiple"
              placeholder="Any"
              searchable={options[name].length > 8}
              searchPlaceholder={`Find a ${title.toLowerCase()}`}
              options={options[name].map(({ id, label }) => ({ id, label }))}
              value={facets[name]}
              onChange={value =>
                set(name, Array.isArray(value) ? value.map(String) : [])
              }
            />
          </div>
        ))}
      </Flex>
      <Text as="p" variant="body-small" color="secondary">
        {FACET_COUNTS_NOTE}
      </Text>
      {active.length > 0 && (
        <Flex gap="2" align="center" style={{ flexWrap: 'wrap' }}>
          <Text variant="body-small" color="secondary">
            Active facets:
          </Text>
          <TagGroup
            aria-label="Active facets"
            onRemove={keys => {
              const removed = active.filter(value =>
                keys.has(`${value.name} ${value.id}`),
              );
              onChange(
                removed.reduce(
                  (next, value) => ({
                    ...next,
                    [value.name]: (next[value.name] as string[]).filter(
                      id => id !== value.id,
                    ),
                  }),
                  facets,
                ),
              );
            }}
          >
            {active.map(value => (
              <Tag
                key={`${value.name} ${value.id}`}
                id={`${value.name} ${value.id}`}
                size="small"
                textValue={value.text}
              >
                {value.text}
              </Tag>
            ))}
          </TagGroup>
          <Button
            variant="tertiary"
            size="small"
            onPress={() => onChange(NO_FACETS)}
          >
            Clear facets
          </Button>
        </Flex>
      )}
    </Flex>
  );
}
