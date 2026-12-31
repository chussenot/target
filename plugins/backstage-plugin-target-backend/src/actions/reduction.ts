// The reduction of ADR 0033: lists cut from their end, under one budget. It computes nothing of the
// analysis, reorders nothing and knows no route. Nothing here comes from Backstage.

/** The most characters of compact JSON an answer holds, counted on one copy of it. */
export const BUDGET = 30_000;

export type Output = Record<string, unknown>;

/**
 * One list the plugin shortened, with its exact size: `atLeast` in place of `total` when the
 * service may have shortened the list too, so that the size is not known.
 */
export type Cut = { path: string; returned: number } & (
  | { total: number }
  | { atLeast: number }
);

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
 * hold is left alone. The length of a list the service may have shortened is not a total: give
 * the `total` that stands beside it, or do not cut it.
 */
export function cutList<T>(
  list: T[],
  limit: number,
  path: string,
  cut: Cut[],
  total = list.length,
): T[] {
  if (list.length <= limit) {
    return list;
  }
  cut.push({ path, returned: limit, total });
  return list.slice(0, limit);
}

/**
 * The same of a list the service may have shortened, when its last item is then the one that says
 * so: that item is kept, after the first ones, and the length is given as what it is.
 */
export function cutOpenList<T>(
  list: T[],
  limit: number,
  path: string,
  cut: Cut[],
): T[] {
  if (list.length <= limit) {
    return list;
  }
  cut.push({ path, returned: limit, atLeast: list.length });
  return [...list.slice(0, limit - 1), ...list.slice(-1)];
}

/**
 * The same of every list of a value, for a route that gives all of them whole but its samples: a
 * `sample` holds the first items of a list, and the `total` beside it is the size of that list.
 */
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
        name === 'sample' && isSample(value)
          ? cutList(value.sample, limit, `${path}.${name}`, cut, value.total)
          : cutLists(member, limit, `${path}.${name}`, cut),
      ]),
    ) as T;
  }
  return value;
}

function isSample(value: object): value is { sample: string[]; total: number } {
  const { sample, total } = value as { sample?: unknown; total?: unknown };
  return Array.isArray(sample) && typeof total === 'number';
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
