import { useApi } from '@backstage/frontend-plugin-api';
import { Alert, Button, Flex, Text, TextField } from '@backstage/ui';
import { useState } from 'react';
import { targetApiRef, type WhatIfResponse } from '../../../api';
import { LoadingState, ProblemState } from '../../../components';
import { UPPER_BOUND } from '../../../wording';
import {
  breakdownRows,
  capped,
  counted,
  moreNotShown,
} from '../DossierPanel/dossierText';
import {
  BeforeAfter,
  Breakdown,
  Id,
  NotShown,
  RefList,
  Section,
} from '../DossierPanel/parts';
import { MAX_REMOVALS, removalCount, type RemovalKind } from './removals';
import { useWhatIf } from './useWhatIf';

/** What every what-if says about itself, before and after it ran. */
export const NOTHING_MODIFIED =
  'Nothing was modified: a what-if is computed from the snapshot and stored nowhere. The catalog, the snapshot and the table above are unchanged.';

/**
 * The what-if of the selected target: remove it, with further entities or declared
 * dependency edges up to the limit of the API, and read what the API computed, before and
 * after. The removals travel as GET parameters; nothing is written anywhere.
 */
export function WhatIfSection(props: {
  target: string;
  snapshot: string;
  onStale: () => void;
}) {
  const { target, snapshot, onStale } = props;
  const api = useApi(targetApiRef);
  const whatIf = useWhatIf(api, target, snapshot);
  const { removals, refusal, result } = whatIf;
  const [node, setNode] = useState('');
  const [edge, setEdge] = useState('');
  const add = (kind: RemovalKind) => {
    if (whatIf.add(kind, kind === 'node' ? node : edge)) {
      (kind === 'node' ? setNode : setEdge)('');
    }
  };

  return (
    <Section
      id="whatif"
      title="What-if: the declared graph without this target"
      caption={NOTHING_MODIFIED}
    >
      <Text as="p" variant="body-small" data-testid="target-whatif-count">
        {removalCount(removals)} of at most {MAX_REMOVALS} removals, entities and
        declared dependency edges together.
      </Text>
      <ul
        aria-label="Removals"
        style={{ margin: 0, paddingLeft: 'var(--bui-space-5)' }}
      >
        <li>
          Entity <Id>{removals.target}</Id> (the selected target)
        </li>
        {removals.nodes.map(ref => (
          <li key={`node ${ref}`}>
            Entity <Id>{ref}</Id>{' '}
            <Button
              variant="tertiary"
              size="small"
              aria-label={`Take ${ref} out of the removals`}
              onPress={() => whatIf.drop('node', ref)}
            >
              Take out
            </Button>
          </li>
        ))}
        {removals.edges.map(id => (
          <li key={`edge ${id}`}>
            Declared dependency edge <Id>{id}</Id>{' '}
            <Button
              variant="tertiary"
              size="small"
              aria-label={`Take the edge ${id} out of the removals`}
              onPress={() => whatIf.drop('edge', id)}
            >
              Take out
            </Button>
          </li>
        ))}
      </ul>
      <Flex gap="3" align="end" style={{ flexWrap: 'wrap' }}>
        <div style={{ flex: '1 1 18rem' }}>
          <TextField
            label="Also remove an entity"
            description="An entity ref: kind:namespace/name."
            size="small"
            value={node}
            onChange={setNode}
          />
        </div>
        <Button variant="secondary" size="small" onPress={() => add('node')}>
          Add the entity
        </Button>
        <div style={{ flex: '1 1 18rem' }}>
          <TextField
            label="Also remove a declared dependency edge"
            description="An edge id, as the dossier lists it: source, class, target."
            size="small"
            value={edge}
            onChange={setEdge}
          />
        </div>
        <Button variant="secondary" size="small" onPress={() => add('edge')}>
          Add the edge
        </Button>
      </Flex>
      {refusal && (
        <Alert
          role="alert"
          status="warning"
          icon
          data-testid="target-whatif-refusal"
          title="Not added"
          description={refusal}
        />
      )}
      <div>
        <Button
          variant="primary"
          isPending={result.status === 'loading'}
          onPress={whatIf.run}
        >
          Run the what-if
        </Button>
      </div>
      {result.status === 'loading' && <LoadingState what="the what-if" />}
      {result.status === 'failed' && (
        <ProblemState error={result.error} onRetry={whatIf.run} onReload={onStale} />
      )}
      {result.status === 'ready' && <WhatIfResult response={result.value} />}
    </Section>
  );
}

/**
 * The sizes of the first components an island leaves, and how many more there are. A size
 * counts every node; the nodes of an excluded type among them are said.
 */
function pieces(
  after: readonly { size: number; excludedTypeMembers: number }[],
): string {
  const { shown, hidden } = capped(after);
  const sizes = shown
    .map(piece =>
      piece.excludedTypeMembers > 0
        ? `${piece.size} (${piece.excludedTypeMembers} of an excluded type)`
        : String(piece.size),
    )
    .join(', ');
  return hidden > 0 ? `${sizes}, ${moreNotShown(hidden)}` : sizes;
}

/** The members of a component that have an excluded type, named; nothing when it has none. */
function excludedMembers(members: { total: number; sample: string[] }): string {
  if (members.total === 0) {
    return '';
  }
  const hidden = moreNotShown(members.total - members.sample.length);
  const names = `${members.sample.join(', ')}${hidden ? ` and ${hidden}` : ''}`;
  return ` ${members.total} of them of an excluded type (${names}),`;
}

/**
 * The result of a what-if, before and after: who loses a required dependency, by system,
 * domain and owner, and how the connected components change. The components are a fact of
 * connectivity, direction dropped: they are counted, and never said to carry a failure.
 */
function WhatIfResult(props: { response: WhatIfResponse }) {
  const { snapshot, data } = props.response;
  const { removed, impact, islands, cycles, blastRadius, labels, betweenness } =
    data;
  const changedIslands = capped(islands.changed);
  const changedCounts = capped(blastRadius.changed);
  const changedLabels = capped(labels.targets);

  return (
    <Flex direction="column" gap="3" data-testid="target-whatif-result">
      <Alert
        status="info"
        icon
        data-testid="target-whatif-unchanged"
        title="Nothing was modified"
        description={`This result was computed on snapshot ${snapshot.id} and is stored nowhere. The table above still shows that snapshot.`}
      />
      <Text as="p" variant="body-small">
        Removed: {counted(removed.nodes.length, 'entity', 'entities')} and{' '}
        {counted(
          removed.edges.length,
          'declared dependency edge',
          'declared dependency edges',
        )}{' '}
        asked for, and with them the{' '}
        {counted(
          removed.edgesOfRemovedNodes,
          'declared dependency edge',
          'declared dependency edges',
        )}{' '}
        of the removed entities.
      </Text>

      <Text as="h4" variant="body-medium" weight="bold">
        Entities that lose a required dependency
      </Text>
      <BeforeAfter
        label="Entities that lose a required dependency"
        first={`Count (${impact.qualifier})`}
        rows={[
          {
            name: 'Entities that lose a required dependency',
            before: 0,
            after: impact.count,
          },
        ]}
      />
      <Text as="p" variant="body-small" color="secondary">
        Before the removal no entity has lost one. After it, {impact.count}{' '}
        do, an {UPPER_BOUND}: every declared dependency is read as required.
      </Text>
      <RefList label="Directly: they require something removed" ids={impact.direct} />
      <RefList
        label="Through chains of declared dependencies"
        ids={impact.transitive}
      />
      <Breakdown
        label="Declared system"
        of="Entities that lose a required dependency"
        rows={breakdownRows(impact.bySystem, impact.undeclaredSystem)}
      />
      <Breakdown
        label="Declared domain"
        of="Entities that lose a required dependency"
        rows={breakdownRows(impact.byDomain)}
      />
      <Breakdown
        label="Declared owner"
        of="Entities that lose a required dependency"
        rows={breakdownRows(impact.byOwner, impact.undeclaredOwner)}
      />

      <Text as="h4" variant="body-medium" weight="bold">
        Connected components of the declared graph, direction dropped
      </Text>
      <BeforeAfter
        label="Connected components and cycles"
        first="Connectivity only"
        rows={[
          {
            name: 'Connected components (islands)',
            before: islands.before,
            after: islands.after,
          },
          {
            name: 'Cycles of declared dependencies',
            before: cycles.before,
            after: cycles.after,
          },
        ]}
      />
      {changedIslands.shown.length > 0 && (
        <ul
          aria-label="Connected components that change"
          style={{ margin: 0, paddingLeft: 'var(--bui-space-5)' }}
        >
          {changedIslands.shown.map(change => (
            <li
              key={change.before.id}
              style={{ fontSize: 'var(--bui-font-size-2, 0.875rem)' }}
            >
              <Id>{change.before.id}</Id>:{' '}
              {counted(change.before.size, 'node', 'nodes')} before,
              {excludedMembers(change.excludedTypeMembers)}{' '}
              {change.removedMembers} of them removed;{' '}
              {change.gone
                ? 'no node of it is left.'
                : `after, ${counted(
                    change.after.length,
                    'component',
                    'components',
                  )} (nodes in each: ${pieces(change.after)}).`}
            </li>
          ))}
        </ul>
      )}
      <NotShown hidden={changedIslands.hidden} />
      <Text as="p" variant="body-small" color="secondary">
        A connected component counts every node of it, entities of an excluded
        type included.
      </Text>

      {changedCounts.shown.length > 0 && (
        <>
          <Text as="h4" variant="body-medium" weight="bold">
            Blast radius of the entities that stay, {blastRadius.qualifier}
          </Text>
          <BeforeAfter
            label="Blast radius of the entities that stay"
            first="Entity"
            rows={changedCounts.shown.map(change => ({
              name: change.ref,
              before: change.before,
              after: change.after,
            }))}
          />
          <NotShown hidden={changedCounts.hidden} />
        </>
      )}

      {changedLabels.shown.length > 0 && (
        <>
          <Text as="h4" variant="body-medium" weight="bold">
            Labels that change
          </Text>
          <ul
            aria-label="Labels that change"
            style={{ margin: 0, paddingLeft: 'var(--bui-space-5)' }}
          >
            {changedLabels.shown.map(change => (
              <li
                key={change.ref}
                style={{ fontSize: 'var(--bui-font-size-2, 0.875rem)' }}
              >
                <Id>{change.ref}</Id>
                {change.lost.length > 0 && `: no longer ${change.lost.join(', ')}`}
                {change.gained.length > 0 && `: now ${change.gained.join(', ')}`}
              </li>
            ))}
          </ul>
          <NotShown hidden={changedLabels.hidden} />
        </>
      )}
      <Text as="p" variant="body-small" color="secondary">
        {betweenness.note}
      </Text>
    </Flex>
  );
}
