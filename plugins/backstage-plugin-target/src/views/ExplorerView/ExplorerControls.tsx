import { Checkbox, CheckboxGroup, Flex, Select, Switch, Text } from '@backstage/ui';
import type { DependencyClass, Direction } from '../../api';
import { BOX_LIMIT, boxesDrawn } from '../../components/GraphCanvas';
import { CLASSES, DEPTHS, DIRECTIONS } from './explorerText';
import type { Settings } from './useExplorer';

/**
 * What is asked of the API, and how the answer is drawn. The direction, the classes and the
 * depth change the request; grouping changes the picture only.
 */
export function ExplorerControls(props: {
  settings: Settings;
  onSettings: (settings: Settings) => void;
  grouped: boolean;
  onGrouped: (grouped: boolean) => void;
  /** The entities drawn: boxes are drawn around up to `BOX_LIMIT` of them. */
  entities?: number;
}) {
  const { settings, onSettings, grouped, onGrouped, entities = 0 } = props;
  return (
    <Flex direction="column" gap="2" data-testid="target-explorer-controls">
      <Flex gap="4" align="start" style={{ flexWrap: 'wrap' }}>
        <div style={{ minWidth: 260, flex: '0 1 320px' }}>
          <Select
            label="Direction"
            size="small"
            options={DIRECTIONS.map(({ id, label }) => ({ id, label }))}
            value={settings.direction}
            onChange={value =>
              value && onSettings({ ...settings, direction: String(value) as Direction })
            }
          />
        </div>
        <div style={{ minWidth: 120, flex: '0 1 140px' }}>
          <Select
            label="Depth"
            size="small"
            options={DEPTHS.map(depth => ({
              id: String(depth),
              label: depth === 1 ? '1 edge away' : `${depth} edges away`,
            }))}
            value={String(settings.depth)}
            onChange={value => value && onSettings({ ...settings, depth: Number(value) })}
          />
        </div>
        <CheckboxGroup
          label="Relation classes"
          orientation="horizontal"
          value={[...settings.classes]}
          onChange={values =>
            onSettings({
              ...settings,
              // In the order of the API, whatever the order they were ticked in.
              classes: CLASSES.map(({ id }) => id).filter(id =>
                (values as string[]).includes(id),
              ) as DependencyClass[],
            })
          }
        >
          {CLASSES.map(({ id, label }) => (
            <Checkbox key={id} value={id}>
              {label}
            </Checkbox>
          ))}
        </CheckboxGroup>
        <Switch
          isSelected={grouped}
          onChange={onGrouped}
          label="Group by system and domain"
        />
      </Flex>
      {grouped && !boxesDrawn(grouped, entities) && (
        <Text as="p" variant="body-small" data-testid="target-explorer-no-boxes">
          No box is drawn: the canvas holds {entities} entities, and boxes are
          drawn around up to {BOX_LIMIT}. The entities of one declared system
          are placed side by side in each layer, and the system of each entity
          is in the list below.
        </Text>
      )}
      <Text as="p" variant="body-small" color="secondary">
        A change of the direction, the classes or the depth asks the API again
        from the centre, and what was expanded is dropped. Grouping only
        changes the picture: it sends no request and moves no arrow.
      </Text>
    </Flex>
  );
}
