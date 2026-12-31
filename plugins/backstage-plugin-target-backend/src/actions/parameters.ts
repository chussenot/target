import type { InputSchema, Zod } from './registerReadAction';

const SNAPSHOT_ID = /^[0-9a-f]{64}$/;

/** The parameter every action takes whose route depends on a snapshot. */
export function snapshot(z: Zod) {
  const refusal =
    'Refine the call: `snapshot` is an id that `get-snapshot` gave, 64 lower-case hexadecimal characters.';
  return z
    .string({ invalid_type_error: refusal })
    .regex(SNAPSHOT_ID, refusal)
    .optional()
    .describe(
      'The id of the snapshot to answer from, as `get-snapshot` gave it: 64 lower-case hexadecimal characters. Passing the same id in every call reads one state of the catalog. Without it, the snapshot served now answers. An id the service no longer holds is refused.',
    );
}

/** The value as a snapshot id, or nothing when it is not one: anything else is not to be logged. */
export function asSnapshotId(value: unknown): string | undefined {
  return typeof value === 'string' && SNAPSHOT_ID.test(value)
    ? value
    : undefined;
}

/**
 * The parameters of an action, refusing any other by its name. The registry gives the caller the
 * issues of the schema as they are, and the one zod has for this holds the names whole: this one
 * comes first, and is the only one. The schema an agent reads is that of `parameters`, strict.
 */
export function strictParameters<I extends InputSchema>(
  z: Zod,
  action: string,
  parameters: I,
): I {
  const known = Object.keys(parameters.shape);
  const schema = z.preprocess((input, context) => {
    const unknown = Object.keys(Object(input)).filter(
      name => !known.includes(name),
    );
    if (unknown.length > 0) {
      context.addIssue({
        code: 'custom',
        fatal: true,
        message: `Refine the call: \`${action}\` does not take ${named(unknown)}. Its parameters: ${known.map(name => `\`${name}\``).join(', ')}.`,
      });
    }
    return input;
  }, parameters.strict());
  // The registry only parses with it and describes it; its type asks for an object schema.
  return schema as unknown as I;
}

/** The first names, in the characters a parameter is made of, and how many more there are. */
function named(names: string[]): string {
  const shown = names
    .slice(0, 3)
    .map(name => `\`${name.slice(0, 40).replace(/[^\w-]/g, '?')}\``)
    .join(', ');
  return names.length > 3 ? `${shown} and ${names.length - 3} more` : shown;
}
