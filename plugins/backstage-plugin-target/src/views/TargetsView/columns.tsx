import {
  Badge,
  Cell,
  CellText,
  Column,
  Flex,
  Text,
  type ColumnConfig,
} from '@backstage/ui';
import type { Dimension, Target, TargetsSort } from '../../api';
import { displayName, formatNumber, shortRef } from '../../components';
import { UPPER_BOUND } from '../../wording';

/** A row of the table: a target of the API, with the key the table needs. */
export type Row = Target & { id: string };

/**
 * The ranking dimensions of the API, one column each, with the value the API ranks by. There
 * is no column that combines them: TARGET has no composite score (ADR 0012).
 */
export const DIMENSIONS: readonly {
  dimension: Dimension;
  label: string;
  value: (target: Target) => number;
}[] = [
  {
    dimension: 'blast-radius',
    label: 'Blast radius',
    value: target => target.blastRadius.count,
  },
  {
    dimension: 'exposure',
    label: 'Exposure',
    value: target => target.exposure.count,
  },
  {
    dimension: 'fan-in',
    label: 'Fan-in',
    value: target => target.fanIn.direct,
  },
  {
    dimension: 'fan-out',
    label: 'Fan-out',
    value: target => target.fanOut.direct,
  },
  {
    dimension: 'depth-above',
    label: 'Depth above',
    value: target => target.depth.above,
  },
  {
    dimension: 'depth-below',
    label: 'Depth below',
    value: target => target.depth.below,
  },
  {
    dimension: 'betweenness',
    label: 'Betweenness',
    value: target => target.betweenness.value,
  },
  {
    dimension: 'dependent-systems',
    label: 'Dependent systems',
    value: target => target.sharing.transitive.systems,
  },
  {
    dimension: 'dependent-owners',
    label: 'Dependent owners',
    value: target => target.sharing.transitive.owners,
  },
];

/** The dimension and the direction of a `sort` parameter. */
export function parseSort(sort: TargetsSort): {
  dimension: Dimension;
  descending: boolean;
} {
  return sort.startsWith('-')
    ? { dimension: sort.slice(1) as Dimension, descending: true }
    : { dimension: sort as Dimension, descending: false };
}

/**
 * The `sort` parameter for a column header that was selected. A dimension that was not the
 * order starts with its greatest value first, which is what a ranking is read for; selecting
 * the same header again reverses it.
 */
export function nextSort(current: TargetsSort, column: string): TargetsSort {
  const { dimension, descending } = parseSort(current);
  const selected = DIMENSIONS.find(d => d.dimension === column)?.dimension;
  if (!selected) {
    return current;
  }
  return selected === dimension && descending ? selected : `-${selected}`;
}

/**
 * The columns: who the target is, as the catalog declares it, then one column per ranking
 * dimension. Only the dimensions sort, and they sort in the API. The name of a target selects
 * it: `dossierHref` gives the address of the Targets view with its dossier open.
 */
export function targetColumns(
  dossierHref?: (target: Target) => string,
): ColumnConfig<Row>[] {
  return [
    {
      id: 'name',
      label: 'Name',
      isRowHeader: true,
      // Wide enough for the ref under the name: it is what tells two targets apart.
      minWidth: 240,
      cell: row => (
        <CellText
          title={displayName(row)}
          description={row.ref}
          href={dossierHref?.(row)}
        />
      ),
    },
    {
      id: 'kind',
      label: 'Kind',
      minWidth: 100,
      cell: row => (
        <CellText title={row.kind} description={row.type ?? undefined} />
      ),
    },
    {
      id: 'system',
      label: 'System',
      minWidth: 170,
      cell: row => <CellText title={shortRef(row.system, 'system')} />,
    },
    {
      id: 'owner',
      label: 'Owner',
      minWidth: 140,
      cell: row => <CellText title={shortRef(row.owner, 'group')} />,
    },
    {
      id: 'labels',
      label: 'Labels',
      // Two or three labels to a line: at one to a line, a target with five makes a row
      // five lines high and the page shows two targets.
      minWidth: 250,
      cell: row => (
        <Cell>
          {row.labels.length > 0 ? (
            <Flex gap="1" style={{ flexWrap: 'wrap' }}>
              {row.labels.map(label => (
                <Badge key={label.id} size="small">
                  {label.displayText}
                </Badge>
              ))}
            </Flex>
          ) : (
            <Text variant="body-small" color="secondary">
              none
            </Text>
          )}
        </Cell>
      ),
    },
    ...DIMENSIONS.map(
      ({ dimension, label, value }): ColumnConfig<Row> => ({
        id: dimension,
        label,
        isSortable: true,
        // The header is written here so that it wraps instead of being cut: the words
        // that go with the blast radius must be readable in full.
        header: () => (
          <Column
            id={dimension}
            allowsSorting
            minWidth={dimension === 'blast-radius' ? 160 : 92}
          >
            <span style={{ whiteSpace: 'normal', lineHeight: 1.25 }}>
              {label}
              {dimension === 'blast-radius' && (
                <Text
                  as="div"
                  variant="body-x-small"
                  color="secondary"
                  style={{ whiteSpace: 'normal', fontWeight: 'normal' }}
                >
                  {UPPER_BOUND}
                </Text>
              )}
            </span>
          </Column>
        ),
        cell: row => (
          <CellText
            title={formatNumber(value(row))}
            // Digits of one width: the values of a column line up and compare by eye.
            style={{ fontVariantNumeric: 'tabular-nums' }}
          />
        ),
      }),
    ),
  ];
}
