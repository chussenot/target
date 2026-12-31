import type { Zod } from './registerReadAction';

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
