import { useRouteRef } from '@backstage/frontend-plugin-api';
import { Badge, Button, Flex, Link, Text } from '@backstage/ui';
import { declaredOrNot, ProblemState } from '../../components';
import {
  catalogEntityRouteRef,
  catalogGraphLocation,
  catalogGraphRouteRef,
  dossierLocation,
  entityRouteParams,
  targetsRouteRef,
} from '../../routes';
import type { DrawnNode } from './canvas';
import { hiddenText, LABEL_TEXT, nodeName, sidesSummary } from './explorerText';
import type { Action } from './useExplorer';

const term = { margin: 0 };

/**
 * The entity selected on the canvas: what the catalog declares about it, as the API returned
 * it, what its two sides mean on the canvas, and what can be done from it. Ownership and
 * containment are read here, as attributes.
 */
export function NodeDetails(props: {
  node: DrawnNode;
  isCentre: boolean;
  expansion: Action;
  onExpand: () => void;
  onCentre: () => void;
  onPathEnd: (end: 'from' | 'to') => void;
  onReload: () => void;
}) {
  const { node, isCentre, expansion } = props;
  const targetsPath = useRouteRef(targetsRouteRef);
  const catalogGraphPath = useRouteRef(catalogGraphRouteRef);
  const catalogEntityPath = useRouteRef(catalogEntityRouteRef);
  const entity = entityRouteParams(node.ref);
  const name = nodeName(node);
  const record = node.record;
  const summary = sidesSummary(name);
  const facts: { name: string; value: string }[] = record
    ? [
        { name: 'Entity', value: record.ref },
        { name: 'Kind', value: record.kind },
        { name: 'Declared type', value: declaredOrNot(record.type) },
        { name: 'Declared owner', value: declaredOrNot(record.owner) },
        { name: 'Declared system', value: declaredOrNot(record.system) },
        {
          name: 'Domain declared by the system',
          value: declaredOrNot(record.domain),
        },
        { name: 'Neighbors not drawn', value: hiddenText(node.hiddenNeighbors) },
        ...(record.platform
          ? [{ name: 'Platform entity', value: 'marked in the configuration' }]
          : []),
        ...(record.excludedType
          ? [
              {
                name: 'Excluded type',
                value:
                  'declared dependency chains cross it; it is never a target and carries no label',
              },
            ]
          : []),
      ]
    : [
        { name: 'Entity', value: node.ref },
        { name: 'Kind', value: node.kind },
        {
          name: 'Declared attributes',
          value:
            'not read yet: the path answer names this entity by its ref only. Expand it to read them.',
        },
      ];

  return (
    <section
      aria-labelledby="target-explorer-details-heading"
      data-testid="target-explorer-details"
      style={{
        border: '1px solid var(--bui-border-1, currentColor)',
        borderRadius: 'var(--bui-radius-3, 8px)',
        padding: 'var(--bui-space-4)',
        display: 'flex',
        flexDirection: 'column',
        gap: 'var(--bui-space-3)',
      }}
    >
      <Text as="h3" variant="title-x-small" id="target-explorer-details-heading">
        Selected: {name}
        {isCentre && ' (the centre)'}
      </Text>
      <dl
        style={{
          display: 'grid',
          gridTemplateColumns: 'minmax(11rem, max-content) 1fr',
          columnGap: 'var(--bui-space-4)',
          rowGap: 'var(--bui-space-1)',
          margin: 0,
          fontSize: 'var(--bui-font-size-2, 0.875rem)',
          overflowWrap: 'anywhere',
        }}
      >
        {facts.map(fact => (
          <div key={fact.name} style={{ display: 'contents' }}>
            <dt>
              <Text variant="body-small" color="secondary">
                {fact.name}
              </Text>
            </dt>
            <dd style={term}>{fact.value}</dd>
          </div>
        ))}
        {record && (
          <div style={{ display: 'contents' }}>
            <dt>
              <Text variant="body-small" color="secondary">
                Labels
              </Text>
            </dt>
            <dd style={term} data-testid="target-explorer-details-labels">
              {record.labels.length === 0
                ? 'none'
                : record.labels.map(label => (
                    <span key={label}>
                      <Badge size="small">{LABEL_TEXT[label] ?? label}</Badge>{' '}
                    </span>
                  ))}
            </dd>
          </div>
        )}
      </dl>
      <div data-testid="target-explorer-sides">
        <Text
          as="p"
          variant="body-small"
          style={{
            borderLeft: '4px solid var(--bui-fg-warning, currentColor)',
            paddingLeft: 'var(--bui-space-2)',
          }}
        >
          {summary.impact}
        </Text>
        <Text
          as="p"
          variant="body-small"
          style={{
            borderLeft: '4px dashed var(--bui-fg-announcement, currentColor)',
            paddingLeft: 'var(--bui-space-2)',
          }}
        >
          {summary.exposure}
        </Text>
        <Text as="p" variant="body-small" color="secondary">
          {summary.caveat}
        </Text>
      </div>
      <Flex gap="2" style={{ flexWrap: 'wrap' }}>
        <Button
          variant="secondary"
          size="small"
          isPending={expansion.status === 'loading'}
          onPress={props.onExpand}
        >
          Expand its neighbors
        </Button>
        {!isCentre && (
          <Button variant="secondary" size="small" onPress={props.onCentre}>
            Centre the explorer here
          </Button>
        )}
        <Button variant="secondary" size="small" onPress={() => props.onPathEnd('from')}>
          Path from here
        </Button>
        <Button variant="secondary" size="small" onPress={() => props.onPathEnd('to')}>
          Path to here
        </Button>
      </Flex>
      {expansion.status === 'failed' && (
        <ProblemState
          error={expansion.error}
          onRetry={props.onExpand}
          onReload={props.onReload}
        />
      )}
      <Flex gap="4" style={{ flexWrap: 'wrap' }} data-testid="target-explorer-links">
        {node.excludedType ? (
          <Text variant="body-small" color="secondary">
            An entity of an excluded type is not a target: it has no dossier.
          </Text>
        ) : (
          targetsPath && (
            <Link href={dossierLocation(targetsPath(), node.ref)}>
              Dossier of this entity
            </Link>
          )
        )}
        {catalogGraphPath ? (
          <Link href={catalogGraphLocation(catalogGraphPath(), node.ref)}>
            Catalog Graph rooted at this entity
          </Link>
        ) : (
          <Text variant="body-small" color="secondary">
            Catalog Graph is not installed in this application: no link to it.
          </Text>
        )}
        {catalogEntityPath && entity && (
          <Link href={catalogEntityPath(entity)}>Catalog entity page</Link>
        )}
      </Flex>
    </section>
  );
}
