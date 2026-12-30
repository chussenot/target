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

/**
 * A declared entity ref in the short form Backstage shows: without the kind when it is the
 * one expected in that place, and without the `default` namespace. `group:default/team-a`
 * as an owner is `team-a`; `user:default/jane` stays `user:jane`.
 */
export function shortRef(
  ref: string | null | undefined,
  expectedKind: string,
): string {
  if (!ref) {
    return declaredOrNot(ref);
  }
  const parts = /^([^:/]+):([^/]+)\/(.+)$/.exec(ref);
  if (!parts) {
    return ref;
  }
  const [, kind, namespace, name] = parts;
  return `${kind === expectedKind ? '' : `${kind}:`}${
    namespace === 'default' ? '' : `${namespace}/`
  }${name}`;
}
