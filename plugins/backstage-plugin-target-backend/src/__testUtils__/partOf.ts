/**
 * Where `part` holds something `whole` does not have at the same place: nothing, when every value
 * kept is where it was. A list of `part` is the beginning of the one of `whole`.
 */
export function misplaced(part: unknown, whole: unknown, path = '$'): string[] {
  if (Array.isArray(part)) {
    return Array.isArray(whole) && part.length <= whole.length
      ? part.flatMap((item, index) =>
          misplaced(item, whole[index], `${path}[${index}]`),
        )
      : [path];
  }
  if (typeof part === 'object' && part !== null) {
    return typeof whole === 'object' && whole !== null && !Array.isArray(whole)
      ? Object.entries(part).flatMap(([name, value]) =>
          Object.hasOwn(whole, name)
            ? misplaced(
                value,
                (whole as Record<string, unknown>)[name],
                `${path}.${name}`,
              )
            : [`${path}.${name}`],
        )
      : [path];
  }
  return Object.is(part, whole) ? [] : [path];
}
