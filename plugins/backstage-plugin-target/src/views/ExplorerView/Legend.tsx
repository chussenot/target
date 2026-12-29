import { Text } from '@backstage/ui';
import { LEGEND } from './explorerText';

/** What the canvas means, in words: every sign of the picture is named here. */
export function Legend() {
  return (
    <details data-testid="target-explorer-legend" open>
      <summary style={{ cursor: 'pointer', fontSize: 'var(--bui-font-size-2, 0.875rem)' }}>
        Legend: an arrow goes from the entity that requires to the entity that is
        required
      </summary>
      <dl
        style={{
          display: 'grid',
          gridTemplateColumns: 'minmax(10rem, max-content) 1fr',
          columnGap: 'var(--bui-space-4)',
          rowGap: 'var(--bui-space-1)',
          margin: 'var(--bui-space-2) 0 0',
        }}
      >
        {LEGEND.map(({ sign, meaning }) => (
          <div key={sign} style={{ display: 'contents' }}>
            <dt>
              <Text variant="body-small" weight="bold">
                {sign}
              </Text>
            </dt>
            <dd style={{ margin: 0 }}>
              <Text variant="body-small">{meaning}</Text>
            </dd>
          </div>
        ))}
      </dl>
    </details>
  );
}
