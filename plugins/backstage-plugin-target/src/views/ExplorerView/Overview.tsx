import { Text } from '@backstage/ui';
import type { CSSProperties } from 'react';
import type { OverviewResponse } from '../../api';

/** The most rows of one table of the overview. What is left out is counted in words. */
export const OVERVIEW_LIMIT = 20;

type Aggregation = OverviewResponse['data']['bySystem'];

const cell: CSSProperties = {
  textAlign: 'left',
  verticalAlign: 'top',
  padding: 'var(--bui-space-1) var(--bui-space-4) var(--bui-space-1) 0',
  fontSize: 'var(--bui-font-size-2, 0.875rem)',
  overflowWrap: 'anywhere',
};
const numeric: CSSProperties = { ...cell, textAlign: 'right', whiteSpace: 'nowrap' };

function NotShown(props: { total: number; shown: number }) {
  const hidden = props.total - props.shown;
  return hidden > 0 ? (
    <Text as="p" variant="body-small" color="secondary" data-testid="target-not-shown">
      {hidden} more not shown.
    </Text>
  ) : null;
}

/**
 * One aggregation of the declared dependency edges: its groups with their entities, then
 * the pairs of groups joined by declared dependency edges, the group that requires first.
 */
function AggregationTables(props: { of: string; aggregation: Aggregation }) {
  const { of, aggregation } = props;
  const groups = aggregation.groups.slice(0, OVERVIEW_LIMIT);
  const edges = aggregation.edges.slice(0, OVERVIEW_LIMIT);
  const label = (ref: string | null) =>
    aggregation.groups.find(group => group.ref === ref)?.label ?? 'not declared';
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 'var(--bui-space-2)' }}>
      <table aria-label={`Entities by declared ${of}`} style={{ borderCollapse: 'collapse' }}>
        <thead>
          <tr>
            <th scope="col" style={cell}>
              Declared {of}
            </th>
            <th scope="col" style={numeric}>
              Entities
            </th>
          </tr>
        </thead>
        <tbody>
          {groups.map(group => (
            <tr key={group.ref ?? ''}>
              <th scope="row" style={{ ...cell, fontWeight: 'normal' }}>
                {group.label}
              </th>
              <td style={numeric}>{group.nodes}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <NotShown total={aggregation.groups.length} shown={groups.length} />
      {aggregation.edges.length === 0 ? (
        <Text as="p" variant="body-small">
          No declared dependency edge joins two different {of}s.
        </Text>
      ) : (
        <>
          <table
            aria-label={`Declared dependency edges between ${of}s`}
            style={{ borderCollapse: 'collapse' }}
          >
            <thead>
              <tr>
                <th scope="col" style={cell}>
                  {of[0].toUpperCase() + of.slice(1)} that requires
                </th>
                <th scope="col" style={cell} />
                <th scope="col" style={cell}>
                  {of[0].toUpperCase() + of.slice(1)} that is required
                </th>
                <th scope="col" style={numeric}>
                  Declared dependency edges
                </th>
              </tr>
            </thead>
            <tbody>
              {edges.map(edge => (
                <tr key={`${edge.source} ${edge.target}`}>
                  <td style={cell}>{label(edge.source)}</td>
                  <td style={cell}>requires</td>
                  <td style={cell}>{label(edge.target)}</td>
                  <td style={numeric}>{edge.edges}</td>
                </tr>
              ))}
            </tbody>
          </table>
          <NotShown total={aggregation.edges.length} shown={edges.length} />
        </>
      )}
    </div>
  );
}

/**
 * The overview: the dependency projection aggregated by system and by domain, as the API
 * counts it. No entity is drawn or listed, and nothing is counted here.
 */
export function Overview(props: { response: OverviewResponse }) {
  const { bySystem, byDomain, excludedNodes, excludedEdges } = props.response.data;
  return (
    <div
      data-testid="target-explorer-overview"
      style={{ display: 'flex', flexDirection: 'column', gap: 'var(--bui-space-4)' }}
    >
      <Text as="p" variant="body-small" color="secondary">
        The declared dependency edges of the snapshot, aggregated. Left out of
        every count: {excludedNodes} entities of an excluded type and{' '}
        {excludedEdges} declared dependency edges with such an end.
      </Text>
      <section aria-labelledby="target-overview-system">
        <Text as="h3" variant="title-x-small" id="target-overview-system">
          By declared system
        </Text>
        <AggregationTables of="system" aggregation={bySystem} />
      </section>
      <section aria-labelledby="target-overview-domain">
        <Text as="h3" variant="title-x-small" id="target-overview-domain">
          By declared domain
        </Text>
        <AggregationTables of="domain" aggregation={byDomain} />
      </section>
    </div>
  );
}
