// The reduction of ADR 0033: lists cut from their end, under one budget. It computes nothing of the
// analysis, reorders nothing and knows no route. Nothing here comes from Backstage.

/** The most characters of compact JSON an answer holds, counted on one copy of it. */
export const BUDGET = 30_000;

export type Output = Record<string, unknown>;

/** One list the plugin shortened. */
export interface Cut {
  path: string;
  returned: number;
  total: number;
}

/** The parameter that bounds the lists of an answer, and the value the caller gave or left. */
export interface Limit {
  parameter: 'limit' | 'listLimit';
  asked: number;
}

/** The answer at one limit, with what the plugin cut of it. */
export interface Attempt {
  output: Output;
  cut: Cut[];
}

/** The size the budget counts. */
export function sizeOf(document: unknown): number {
  return JSON.stringify(document).length;
}

/**
 * The first items of one list the service gave whole, with a record of the cut. What the items
 * hold is left alone. Never for a list the service may have shortened: its length is not a total.
 */
export function cutList<T>(
  list: T[],
  limit: number,
  path: string,
  cut: Cut[],
): T[] {
  if (list.length <= limit) {
    return list;
  }
  cut.push({ path, returned: limit, total: list.length });
  return list.slice(0, limit);
}

/** The same of every list of a value, for a route that gives all of them whole. */
export function cutLists<T>(
  value: T,
  limit: number,
  path: string,
  cut: Cut[],
): T {
  if (Array.isArray(value)) {
    return cutList(value, limit, path, cut).map((item, index) =>
      cutLists(item, limit, `${path}[${index}]`, cut),
    ) as T;
  }
  if (typeof value === 'object' && value !== null) {
    return Object.fromEntries(
      Object.entries(value).map(([name, member]) => [
        name,
        cutLists(member, limit, `${path}.${name}`, cut),
      ]),
    ) as T;
  }
  return value;
}

/**
 * The answer under the budget, or the size of the smallest one there is. With a limit, that limit
 * is halved, down to 1, until the answer fits; the answer then says which limit applied, whether
 * the budget lowered it, and what was cut.
 */
export async function withinBudget(
  attempt: (limit: number) => Promise<Attempt>,
  limit?: Limit,
): Promise<{ output: Output } | { size: number }> {
  let applied = limit?.asked ?? 1;
  for (;;) {
    const { output, cut } = await attempt(applied);
    const document = limit
      ? {
          ...output,
          listLimit: {
            parameter: limit.parameter,
            applied,
            loweredByBudget: applied < limit.asked,
          },
          cut,
        }
      : output;
    const size = sizeOf(document);
    if (size <= BUDGET) {
      return { output: document };
    }
    if (applied <= 1) {
      return { size };
    }
    applied = Math.floor(applied / 2);
  }
}
