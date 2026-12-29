import { Alert, Button, Flex, Text } from '@backstage/ui';
import { ProblemState } from '../../components';
import type { Action, PathState } from './useExplorer';

/**
 * The path between two entities: its two ends, the request, and what the API answered. A
 * path goes along the arrows: the first entity requires the last one through it. When the
 * API finds none, that is said and nothing else: the other direction is not offered.
 */
export function PathSection(props: {
  path: PathState;
  request: Action;
  nameOf: (entityRef: string) => string;
  onFind: () => void;
  onClear: () => void;
  onReload: () => void;
}) {
  const { path, request, nameOf, onFind, onClear, onReload } = props;
  const { from, to, result } = path;
  return (
    <section
      aria-labelledby="target-explorer-path-heading"
      data-testid="target-explorer-path"
      style={{ display: 'flex', flexDirection: 'column', gap: 'var(--bui-space-2)' }}
    >
      <Text as="h3" variant="title-x-small" id="target-explorer-path-heading">
        Declared dependency path
      </Text>
      <Text as="p" variant="body-small" color="secondary">
        The shortest chain of declared dependencies along which the first entity
        requires the second, as the API returns it. Name the two ends from the
        selected entity or from a search result.
      </Text>
      <Text as="p" variant="body-small" data-testid="target-explorer-path-ends">
        From (requires): {from ? <code>{from}</code> : 'not chosen'}. To (is
        required): {to ? <code>{to}</code> : 'not chosen'}.
      </Text>
      <Flex gap="2" style={{ flexWrap: 'wrap' }}>
        <Button
          variant="secondary"
          size="small"
          isDisabled={!from || !to}
          isPending={request.status === 'loading'}
          onPress={onFind}
        >
          Show the declared dependency path
        </Button>
        {(from || to) && (
          <Button variant="tertiary" size="small" onPress={onClear}>
            Clear the path
          </Button>
        )}
      </Flex>
      {request.status === 'failed' && (
        <ProblemState error={request.error} onRetry={onFind} onReload={onReload} />
      )}
      {result && !result.found && (
        <Alert
          status="info"
          icon
          data-testid="target-explorer-no-path"
          title={`No declared dependency path exists from ${nameOf(result.from)} to ${nameOf(result.to)}`}
          description="The catalog declares no chain of dependencies along which the first requires the second. Nothing is highlighted."
        />
      )}
      {result?.found && (
        <div data-testid="target-explorer-path-found">
          <Text as="p" variant="body-small">
            {nameOf(result.from)} requires {nameOf(result.to)} through{' '}
            {result.length === 1 ? '1 declared dependency edge' : `${result.length} declared dependency edges`}
            . The path is highlighted and the rest of the canvas is subdued. This
            is the one path the API returns; every declared dependency is read
            as required.
          </Text>
          <ol
            aria-label="The entities of the path, each requiring the next"
            style={{ margin: 0, paddingLeft: 'var(--bui-space-5)' }}
          >
            {(result.nodes ?? []).map((step, index, steps) => (
              <li key={step.ref} style={{ fontSize: 'var(--bui-font-size-2, 0.875rem)' }}>
                <code>{step.ref}</code>
                {step.excludedType && ' (excluded type, crossed)'}
                {index < steps.length - 1 && ' requires'}
              </li>
            ))}
          </ol>
        </div>
      )}
    </section>
  );
}
