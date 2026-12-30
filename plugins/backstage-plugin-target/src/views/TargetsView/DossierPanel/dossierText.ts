import type { Dossier, DossierConfidence, Evidence, Sample } from '../../../api';
import { declaredOrNot, formatNumber } from '../../../components';
import { UPPER_BOUND } from '../../../wording';

/** The most items of one list the panel shows. What is left out is counted in words. */
export const LIST_LIMIT = 10;

/**
 * The first items of a list and how many are left out. `total` is the count the API states
 * for the list, which is the one that counts: never the length of what is at hand.
 */
export function capped<T>(
  items: readonly T[],
  total: number = items.length,
  limit: number = LIST_LIMIT,
): { shown: T[]; hidden: number } {
  const shown = items.slice(0, limit);
  return { shown, hidden: Math.max(total - shown.length, 0) };
}

/** What is said of the items a list leaves out; nothing when it leaves none out. */
export function moreNotShown(hidden: number): string {
  return hidden > 0 ? `${hidden} more not shown` : '';
}

/** A sample of the API: its exact total, then the ids it holds, then what it leaves out. */
export function sampleText(sample: Sample): string {
  if (sample.total === 0 || sample.sample.length === 0) {
    return String(sample.total);
  }
  const hidden = moreNotShown(sample.total - sample.sample.length);
  return `${sample.total}: ${sample.sample.join(', ')}${hidden ? ` and ${hidden}` : ''}`;
}

/** One line of evidence: what was measured, and its value, both as text. */
export type Fact = { name: string; value: string };

const rankText = (
  rank: number,
  population: number,
  topPercent: number,
  topRank: number,
) =>
  `${rank} of ${population}; the top ${topPercent} percent ends at rank ${topRank}`;

/**
 * The sizes of the pieces, in the order of the API, a size that repeats written once with
 * the number of pieces that have it: a hub of a real catalog leaves hundreds of pieces of 1.
 */
export function sizesText(pieces: readonly number[]): string {
  const runs: { size: number; count: number }[] = [];
  for (const size of pieces) {
    const last = runs[runs.length - 1];
    if (last?.size === size) {
      last.count += 1;
    } else {
      runs.push({ size, count: 1 });
    }
  }
  return runs
    .map(({ size, count }) => (count > 1 ? `${size} (${count} pieces)` : String(size)))
    .join(', ');
}

/**
 * The evidence of a label as lines of text: the thresholds applied and the values, read from
 * the API and never computed here. A separation is a fact of connectivity with the direction
 * dropped: it is worded as sizes of pieces, never as something that travels.
 */
export function evidenceFacts(evidence: Evidence): Fact[] {
  switch (evidence.kind) {
    case 'rank':
      return [
        { name: evidence.metric, value: String(evidence.value) },
        { name: 'Floor', value: String(evidence.floor) },
        {
          name: 'Rank',
          value: rankText(
            evidence.rank,
            evidence.population,
            evidence.topPercent,
            evidence.topRank,
          ),
        },
        { name: 'Counted', value: sampleText(evidence.ids) },
      ];
    case 'transit':
      return [
        { name: 'Betweenness', value: formatNumber(evidence.betweenness) },
        {
          name: 'Before normalization',
          value: formatNumber(evidence.beforeNormalization),
        },
        { name: 'Transit floor', value: String(evidence.floor) },
        {
          name: 'Rank',
          value: rankText(
            evidence.rank,
            evidence.population,
            evidence.topPercent,
            evidence.topRank,
          ),
        },
        ...(evidence.fanIn === null
          ? []
          : [{ name: 'Direct fan-in', value: String(evidence.fanIn) }]),
        ...(evidence.fanOut === null
          ? []
          : [{ name: 'Direct fan-out', value: String(evidence.fanOut) }]),
        ...edgeFacts(evidence.edgeIds),
      ];
    case 'separation':
      return [
        {
          name: 'Nodes outside the largest piece without it',
          value: String(evidence.separated),
        },
        { name: 'Sizes of the pieces', value: sizesText(evidence.pieces) },
        { name: 'Separated floor', value: String(evidence.floor) },
        {
          name: 'Island of the declared graph, direction dropped',
          value: `${evidence.island} (${evidence.islandSize} nodes)`,
        },
        ...edgeFacts(evidence.edgeIds),
      ];
    case 'cycle':
      return [
        { name: 'Cycle of declared dependencies', value: evidence.group },
        { name: 'Members', value: String(evidence.size) },
        {
          name: 'Members of an excluded type',
          value: String(evidence.excludedTypeMembers),
        },
        {
          name: 'Through a multi-provider API',
          value: evidence.throughMultiProviderApi ? 'yes' : 'no',
        },
      ];
    case 'sharing':
      return [
        {
          name: 'Declared systems of the direct dependents',
          value: sampleText(evidence.systems),
        },
        {
          name: 'Declared owners of the direct dependents',
          value: sampleText(evidence.owners),
        },
        { name: 'Direct dependents', value: sampleText(evidence.ids) },
      ];
    case 'blastRadius':
      return [
        {
          name: `Blast radius (${UPPER_BOUND})`,
          value: String(evidence.value),
        },
        { name: 'Potential SPOF floor', value: String(evidence.floor) },
        {
          name: 'Declared systems of the transitive dependents',
          value: sampleText(evidence.systems),
        },
        {
          name: 'Declared owners of the transitive dependents',
          value: sampleText(evidence.owners),
        },
        {
          name: 'Multi-provider APIs inside the blast radius',
          value: sampleText(evidence.throughMultiProviderApi),
        },
      ];
    default:
      return [];
  }
}

function edgeFacts(edgeIds: readonly string[]): Fact[] {
  return edgeIds.length > 0
    ? [{ name: 'Declared dependency edges', value: edgeIds.join('; ') }]
    : [];
}

/** One row of a breakdown: a declared value, or what declares none, and its count. */
export type BreakdownRow = { name: string; count: number };

/**
 * A breakdown of the API as rows, in the order the API gives, and last the entities that
 * declare no value when there are any.
 */
export function breakdownRows(
  counts: Record<string, number>,
  undeclared: number = 0,
): BreakdownRow[] {
  const rows = Object.entries(counts).map(([name, count]) => ({ name, count }));
  return undeclared > 0
    ? [...rows, { name: declaredOrNot(null), count: undeclared }]
    : rows;
}

/** One check of the confidence: its name, whether it passed, and what it read. */
export type ConfidenceCheck = { name: string; passed: boolean; detail: string };

/** The four checks behind a confidence level, each as the API reports it. */
export function confidenceChecks(
  confidence: DossierConfidence,
): ConfidenceCheck[] {
  const { ownerDeclared, systemDeclared, definitionsParsed, neighborsDeclaring } =
    confidence;
  return [
    {
      name: 'Owner declared',
      passed: ownerDeclared.passed,
      detail: declaredOrNot(ownerDeclared.declared),
    },
    {
      name: 'System declared',
      passed: systemDeclared.passed,
      detail: declaredOrNot(systemDeclared.declared),
    },
    {
      name: 'API definitions parsed',
      passed: definitionsParsed.passed,
      detail: `${definitionsParsed.notParsed.count} of ${definitionsParsed.apis.count} APIs not parsed`,
    },
    {
      name: 'Neighbors that declare a dependency edge themselves',
      passed: neighborsDeclaring.passed,
      detail: `${neighborsDeclaring.declaring.count} of ${neighborsDeclaring.neighbors.count} direct neighbors; at least a share of ${neighborsDeclaring.threshold} is needed`,
    },
  ];
}

type Definition = Dossier['surfaces']['apis'][number]['definition'];

/** What was read of the definition of an API: its format, its status and the reason given. */
export function definitionText(definition: Definition): string {
  const reason = definition.reason ? `: ${definition.reason}` : '';
  return `${definition.format} definition, ${definition.status}${reason}`;
}

type Operation = Dossier['surfaces']['apis'][number]['operations']['operations'][number];

/**
 * One operation of an API definition, as one line: an HTTP method and its path, an action on
 * a channel, a method of a service, or a field of a root type.
 */
export function operationText(operation: Operation): string {
  if ('path' in operation) {
    return `${operation.method} ${operation.path}`;
  }
  if ('channel' in operation) {
    return `${operation.action} ${operation.channel}`;
  }
  if ('service' in operation) {
    return `${operation.service}.${operation.method}`;
  }
  return `${operation.root} ${operation.field}`;
}

/** A count with its noun, in the singular for one: `1 entity`, `4 entities`. */
export function counted(count: number, one: string, many: string): string {
  return `${count} ${count === 1 ? one : many}`;
}

/** A text cut at `limit` characters, saying how many it leaves out. */
export function clamped(text: string, limit: number): string {
  return text.length <= limit
    ? text
    : `${text.slice(0, limit)}… (${text.length - limit} more characters not shown)`;
}
