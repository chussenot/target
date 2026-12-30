import { Button, Flex, SearchField, Text } from '@backstage/ui';
import { displayName, LoadingState, ProblemState } from '../../components';
import { SEARCH_LIMIT, type SearchState } from './useExplorer';

/**
 * The search field of the explorer and its answer: the first targets whose name or title
 * holds the text, as the API orders them, and how many more match. Choosing one centres the
 * explorer on it; beside a canvas, one can also be named as an end of a path.
 */
export function EntitySearch(props: {
  state: SearchState;
  onSearch: (text: string) => void;
  onChoose: (entityRef: string) => void;
  /** Names a search result as the start or the end of a path. Absent: no such control. */
  onPathEnd?: (end: 'from' | 'to', entityRef: string) => void;
  onReload: () => void;
}) {
  const { state, onSearch, onChoose, onPathEnd, onReload } = props;
  return (
    <Flex direction="column" gap="2" data-testid="target-explorer-search">
      <div style={{ maxWidth: 480 }}>
        <SearchField
          label="Find an entity by name"
          description="Searches the names and titles of the targets of this snapshot. Press Enter to search."
          placeholder="A name or a title"
          size="small"
          maxLength={128}
          onSubmit={onSearch}
          onClear={() => onSearch('')}
        />
      </div>
      {state.status === 'loading' && <LoadingState what="the search results" />}
      {state.status === 'failed' && (
        <ProblemState
          error={state.error}
          onRetry={() => onSearch(state.text)}
          onReload={onReload}
        />
      )}
      {state.status === 'ready' && (
        <div data-testid="target-explorer-search-results">
          <Text as="p" variant="body-small" role="status">
            {state.matched === 0
              ? `No target has "${state.text}" in its name or title.`
              : `${state.matched} ${
                  state.matched === 1 ? 'target has' : 'targets have'
                } "${state.text}" in their name or title.`}
            {state.matched > state.targets.length &&
              ` The first ${state.targets.length} are listed; ${
                state.matched - state.targets.length
              } more not shown: search for a longer text.`}
          </Text>
          {state.targets.length > 0 && (
            <ul
              aria-label="Search results"
              style={{ margin: 0, paddingLeft: 0, listStyle: 'none' }}
            >
              {state.targets.slice(0, SEARCH_LIMIT).map(target => (
                <li key={target.ref}>
                  <Flex gap="2" align="center" style={{ flexWrap: 'wrap' }}>
                    <Button
                      variant="tertiary"
                      size="small"
                      onPress={() => onChoose(target.ref)}
                      aria-label={`Centre the explorer on ${displayName(target)}`}
                    >
                      {displayName(target)}
                    </Button>
                    <Text variant="body-small" color="secondary">
                      {target.kind} <code>{target.ref}</code>
                    </Text>
                    {onPathEnd && (
                      <>
                        <Button
                          variant="tertiary"
                          size="small"
                          onPress={() => onPathEnd('from', target.ref)}
                          aria-label={`Path from ${displayName(target)}`}
                        >
                          Path from here
                        </Button>
                        <Button
                          variant="tertiary"
                          size="small"
                          onPress={() => onPathEnd('to', target.ref)}
                          aria-label={`Path to ${displayName(target)}`}
                        >
                          Path to here
                        </Button>
                      </>
                    )}
                  </Flex>
                </li>
              ))}
            </ul>
          )}
        </div>
      )}
    </Flex>
  );
}
