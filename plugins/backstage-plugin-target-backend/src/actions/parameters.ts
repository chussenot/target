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

/** `kind:namespace/name`, in any case, as the service reads it. A value of the API holds at most 512 bytes. */
const ENTITY_REF = /^[^\s:/]+:[^\s:/]+\/[^\s:/]+$/;
const MAX_REF_LENGTH = 512;
/** The most values of one filter: what an agent can mean, and far under the 128 parameters of a request. */
const MAX_VALUES = 20;

const REF_FORM =
  'an entity ref in full, `kind:namespace/name`, such as `resource:default/db`';

/** One entity ref. */
export function entityRef(z: Zod, name: string, description: string) {
  const refusal = `Refine the call: \`${name}\` is ${REF_FORM}.`;
  return z
    .string({ required_error: refusal, invalid_type_error: refusal })
    .max(MAX_REF_LENGTH, refusal)
    .regex(ENTITY_REF, refusal)
    .describe(`${description} It is ${REF_FORM}.`);
}

/** A filter on entity refs: absent, or one at least, since an empty list would filter nothing. */
export function entityRefs(
  z: Zod,
  name: string,
  description: string,
  maximum = MAX_VALUES,
) {
  const refusal = `Refine the call: \`${name}\` is a list of 1 to ${maximum} entity refs, each in full, \`kind:namespace/name\`.`;
  return z
    .array(
      z
        .string({ invalid_type_error: refusal })
        .max(MAX_REF_LENGTH, refusal)
        .regex(ENTITY_REF, refusal),
      { invalid_type_error: refusal },
    )
    .min(1, refusal)
    .max(maximum, refusal)
    .optional()
    .describe(`${description} Each is ${REF_FORM}.`);
}

/** `source class target`, with one space between them. */
const EDGE_ID = /^[^\s:/]+:[^\s:/]+\/[^\s:/]+ [a-z-]+ [^\s:/]+:[^\s:/]+\/[^\s:/]+$/;

const EDGE_FORM =
  'the id of a declared dependency edge, `source class target`, as the edges of `get-neighbourhood` and the `edgeIds` of `find-path` give it, such as `component:default/orders infrastructure resource:default/db`';

/** One id of a declared dependency edge. */
export function edgeId(z: Zod, name: string, description: string) {
  const refusal = `Refine the call: \`${name}\` is the id of a declared dependency edge, \`source class target\`.`;
  return z
    .string({ invalid_type_error: refusal })
    .max(MAX_REF_LENGTH, refusal)
    .regex(EDGE_ID, refusal)
    .describe(`${description} It is ${EDGE_FORM}.`);
}

/** The id of a proposal. The service compares it, and gives it a meaning. */
export function proposalId(z: Zod, name: string, description: string) {
  const refusal = `Refine the call: \`${name}\` is the id of a proposal, as \`list-proposals\` gives it.`;
  return z
    .string({ required_error: refusal, invalid_type_error: refusal })
    .max(MAX_REF_LENGTH, refusal)
    .regex(/^\S+$/, refusal)
    .describe(
      `${description} It is an id that \`list-proposals\` gives, such as \`tgt-orders-97126965a5\`.`,
    );
}

/** The ids of declared dependency edges: absent, or one at least. */
export function edgeIds(
  z: Zod,
  name: string,
  maximum: number,
  description: string,
) {
  const refusal = `Refine the call: \`${name}\` is a list of 1 to ${maximum} ids of declared dependency edges, each \`source class target\`.`;
  return z
    .array(
      z
        .string({ invalid_type_error: refusal })
        .max(MAX_REF_LENGTH, refusal)
        .regex(EDGE_ID, refusal),
      { invalid_type_error: refusal },
    )
    .min(1, refusal)
    .max(maximum, refusal)
    .optional()
    .describe(`${description} Each is ${EDGE_FORM}.`);
}

type Values = readonly [string, ...string[]];

/** One value of an enumeration of the HTTP API. */
export function oneOf<const V extends Values>(
  z: Zod,
  name: string,
  values: V,
  description: string,
) {
  return z
    .enum(values, {
      errorMap: () => ({
        message: `Refine the call: \`${name}\` is one of ${values.join(', ')}.`,
      }),
    })
    .describe(description);
}

/** Some values of an enumeration of the HTTP API: absent, or one at least. */
export function someOf<const V extends Values>(
  z: Zod,
  name: string,
  values: V,
  description: string,
) {
  const refusal = `Refine the call: \`${name}\` is a list of one or more of ${values.join(', ')}.`;
  return z
    .array(
      z.enum(values, { errorMap: () => ({ message: refusal }) }),
      { invalid_type_error: refusal },
    )
    .min(1, refusal)
    .max(values.length, refusal)
    .optional()
    .describe(description);
}

/** A text the service compares or decodes, no longer than it takes. */
export function text(
  z: Zod,
  name: string,
  maximum: number,
  description: string,
) {
  const refusal = `Refine the call: \`${name}\` is a text of 1 to ${maximum} characters.`;
  return z
    .string({ invalid_type_error: refusal })
    .min(1, refusal)
    .max(maximum, refusal)
    .optional()
    .describe(description);
}

/** A whole number from 1 to a maximum. */
export function wholeNumber(
  z: Zod,
  name: string,
  maximum: number,
  otherwise: number,
  description: string,
) {
  const refusal = `Refine the call: \`${name}\` is a whole number from 1 to ${maximum}.`;
  return z
    .number({ invalid_type_error: refusal })
    .int(refusal)
    .min(1, refusal)
    .max(maximum, refusal)
    .default(otherwise)
    .describe(
      `${description} A whole number from 1 to ${maximum}, ${otherwise} by default.`,
    );
}

/** The parameter that bounds each list of an answer. */
export function listLimit(z: Zod) {
  return wholeNumber(
    z,
    'listLimit',
    100,
    10,
    'The most items given of each list. The number beside a list is always that of the whole list.',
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
 * comes first, and is the only one. `together` is asked last, of parameters that are each valid.
 * The schema an agent reads is that of `parameters`, strict.
 */
export function strictParameters<I extends InputSchema>(
  z: Zod,
  action: string,
  parameters: I,
  together?: (input: I['_output']) => string | undefined,
): I {
  const known = Object.keys(parameters.shape);
  const strict = z.preprocess((input, context) => {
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
  const schema = strict.superRefine((input, context) => {
    const refusal = together?.(input);
    if (refusal) {
      context.addIssue({ code: 'custom', message: refusal });
    }
  });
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
