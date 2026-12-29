/**
 * The name an entity is shown under: its title when the catalog declares one, else its name.
 * The result is catalog text: render it as a React text node, never as markup.
 */
export function displayName(entity: {
  name: string;
  title?: string | null;
}): string {
  return entity.title?.trim() ? entity.title : entity.name;
}

/** The text of a declared attribute that may be absent, such as an owner or a system. */
export function declaredOrNot(value: string | null | undefined): string {
  return value ?? 'not declared';
}
