import { Text } from '@backstage/ui';
import type { CSSProperties, ReactNode } from 'react';
import type { DossierEntity } from '../../../api';
import { declaredOrNot } from '../../../components';
import {
  capped,
  moreNotShown,
  type BreakdownRow,
  type Fact,
} from './dossierText';

// The small pieces every section of the dossier and of the what-if is made of. Each renders
// what it is given as React text: a string of the API is never read as markup.

/** A cell of the tables of the panel. */
export const cell: CSSProperties = {
  textAlign: 'left',
  verticalAlign: 'top',
  padding: 'var(--bui-space-1) var(--bui-space-3) var(--bui-space-1) 0',
  fontSize: 'var(--bui-font-size-2, 0.875rem)',
  // A long ref breaks where it must for the table to fit a narrow page.
  overflowWrap: 'anywhere',
};
const numeric: CSSProperties = { ...cell, textAlign: 'right', whiteSpace: 'nowrap' };

/** A section of the panel: a region a screen reader can reach by its heading. */
export function Section(props: {
  title: string;
  id: string;
  caption?: ReactNode;
  style?: CSSProperties;
  children: ReactNode;
}) {
  const headingId = `target-${props.id}-heading`;
  return (
    <section
      aria-labelledby={headingId}
      data-testid={`target-${props.id}`}
      style={{
        display: 'flex',
        flexDirection: 'column',
        gap: 'var(--bui-space-2)',
        ...props.style,
      }}
    >
      <Text as="h3" variant="title-x-small" id={headingId}>
        {props.title}
      </Text>
      {props.caption && (
        <Text as="p" variant="body-small" color="secondary">
          {props.caption}
        </Text>
      )}
      {props.children}
    </section>
  );
}

/** A value read from the catalog or computed from it: an id, shown as code, as text. */
export function Id(props: { children: string }) {
  return <code style={{ overflowWrap: 'anywhere' }}>{props.children}</code>;
}

/** What a list says of the items it does not show. Nothing when it shows them all. */
export function NotShown(props: { hidden: number }) {
  const text = moreNotShown(props.hidden);
  return text ? (
    <Text as="p" variant="body-small" color="secondary" data-testid="target-not-shown">
      {text}.
    </Text>
  ) : null;
}

/** Names and values, as a description list. */
export function Facts(props: { facts: readonly Fact[] }) {
  return (
    <dl
      style={{
        display: 'grid',
        // One width for the names of every list of the dossier, so that the values of
        // one label line up with those of the next; a long name wraps.
        gridTemplateColumns: 'minmax(8rem, 20rem) 1fr',
        columnGap: 'var(--bui-space-4)',
        rowGap: 'var(--bui-space-1)',
        margin: 0,
      }}
    >
      {props.facts.map(fact => (
        <div key={fact.name} style={{ display: 'contents' }}>
          <dt style={{ ...cell, padding: 0 }}>
            <Text variant="body-small" color="secondary">
              {fact.name}
            </Text>
          </dt>
          <dd style={{ ...cell, padding: 0, margin: 0 }}>{fact.value}</dd>
        </div>
      ))}
    </dl>
  );
}

/**
 * Entity refs, the first ones, with the count the API states and what is left out.
 * `count` is the size of the whole list.
 */
export function RefList(props: {
  label: string;
  ids: readonly string[];
  count?: number;
}) {
  const { label, ids } = props;
  const count = props.count ?? ids.length;
  const { shown, hidden } = capped(ids, count);
  return (
    <div>
      <Text as="p" variant="body-small">
        <strong>
          {label}: {count}
        </strong>
        {count === 0 && ' (none declared)'}
      </Text>
      {shown.length > 0 && (
        <ul
          aria-label={label}
          style={{ margin: 0, paddingLeft: 'var(--bui-space-5)' }}
        >
          {shown.map(id => (
            <li key={id} style={{ fontSize: 'var(--bui-font-size-2, 0.875rem)' }}>
              <Id>{id}</Id>
            </li>
          ))}
        </ul>
      )}
      <NotShown hidden={hidden} />
    </div>
  );
}

/** Entities with their kind and their declared system and owner, the first ones. */
export function EntityTable(props: {
  label: string;
  entities: readonly DossierEntity[];
  count: number;
}) {
  const { label, entities, count } = props;
  const { shown, hidden } = capped(entities, count);
  return (
    <div>
      <Text as="p" variant="body-small">
        <strong>
          {label}: {count}
        </strong>
        {count === 0 && ' (none declared)'}
      </Text>
      {shown.length > 0 && (
        <table aria-label={label} style={{ borderCollapse: 'collapse' }}>
          <thead>
            <tr>
              {['Entity', 'Kind', 'Declared system', 'Declared owner'].map(name => (
                <th key={name} scope="col" style={cell}>
                  {name}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {shown.map(entity => (
              <tr key={entity.ref}>
                <th scope="row" style={{ ...cell, fontWeight: 'normal' }}>
                  <Id>{entity.ref}</Id>
                </th>
                <td style={{ ...cell, whiteSpace: 'nowrap' }}>{entity.kind}</td>
                <td style={cell}>{declaredOrNot(entity.system)}</td>
                <td style={cell}>{declaredOrNot(entity.owner)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <NotShown hidden={hidden} />
    </div>
  );
}

/** A breakdown: one row per declared value, with its count, the first ones. */
export function Breakdown(props: {
  label: string;
  of: string;
  rows: readonly BreakdownRow[];
}) {
  const { label, of, rows } = props;
  const { shown, hidden } = capped(rows);
  if (rows.length === 0) {
    return (
      <Text as="p" variant="body-small">
        <strong>{label}:</strong> none declared
      </Text>
    );
  }
  return (
    <div>
      <table aria-label={label} style={{ borderCollapse: 'collapse' }}>
        <thead>
          <tr>
            <th scope="col" style={cell}>
              {label}
            </th>
            <th scope="col" style={numeric}>
              {of}
            </th>
          </tr>
        </thead>
        <tbody>
          {shown.map(row => (
            <tr key={row.name}>
              <th scope="row" style={{ ...cell, fontWeight: 'normal' }}>
                {row.name}
              </th>
              <td style={numeric}>{row.count}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <NotShown hidden={hidden} />
    </div>
  );
}

/** A table of values before and after, one row per thing compared. */
export function BeforeAfter(props: {
  label: string;
  first: string;
  rows: readonly { name: string; before: ReactNode; after: ReactNode }[];
}) {
  // In a block of its own: as the child of a column, the table would take its whole width
  // and put the numbers far from what they count.
  return (
    <div>
    <table aria-label={props.label} style={{ borderCollapse: 'collapse' }}>
      <thead>
        <tr>
          <th scope="col" style={cell}>
            {props.first}
          </th>
          <th scope="col" style={numeric}>
            Before
          </th>
          <th scope="col" style={numeric}>
            After
          </th>
        </tr>
      </thead>
      <tbody>
        {props.rows.map(row => (
          <tr key={row.name}>
            <th scope="row" style={{ ...cell, fontWeight: 'normal' }}>
              {row.name}
            </th>
            <td style={numeric}>{row.before}</td>
            <td style={numeric}>{row.after}</td>
          </tr>
        ))}
      </tbody>
    </table>
    </div>
  );
}
