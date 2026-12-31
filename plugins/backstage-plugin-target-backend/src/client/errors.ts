import {
  InputError,
  NotAllowedError,
  NotFoundError,
  ServiceUnavailableError,
} from '@backstage/errors';

/** What a refusal of the service gives a message: a name and a number, no text of the service. */
interface Refusal {
  /** The query parameter at fault. */
  parameter?: string;
  /** Whether the parameter names a component of an excluded type. */
  excludedType?: boolean;
  /** The seconds of `Retry-After`. */
  retryAfterSeconds?: number;
}

type ErrorOf = (refusal: Refusal) => Error;

/**
 * The delay given when `busy` comes without a readable `Retry-After`: the one the service sends
 * by default.
 */
const DEFAULT_RETRY_AFTER_SECONDS = 1;

const UNAVAILABLE = 'the TARGET service is unavailable';

/** Another call can pass, later: nobody has to act on the configuration. */
function unavailableForNow(why: string): Error {
  return new ServiceUnavailableError(
    `Stop, or try again later: ${UNAVAILABLE}. ${why}`,
  );
}

/** No call passes until somebody acts. The reason is for the log, never for the caller. */
function unavailableUntilRepaired(): Error {
  return new ServiceUnavailableError(
    `Stop: ${UNAVAILABLE}, and calling again does not help. The operator of the instance finds the reason in the log of the plugin.`,
  );
}

/**
 * Every problem of the service, by the `type` of its document, and what the caller is told: to
 * refine the call, to wait or to stop. The list is that of `crates/target-cli/src/serve/problem.rs`;
 * a test compares the two.
 */
const PROBLEMS: ReadonlyMap<string, ErrorOf> = new Map<string, ErrorOf>([
  [
    'invalid-parameter',
    ({ parameter, excludedType }) =>
      new InputError(
        parameter && excludedType
          ? `Refine the call: \`${parameter}\` names a component of an excluded type, which this tool does not take. \`analysis.excludedTypes\` of \`get-snapshot\` names the types. \`get-neighbourhood\` and \`simulate-removal\` take it.`
          : `Refine the call: the service refused ${
              parameter ? `the parameter \`${parameter}\`` : 'its parameters'
            }. The description of the tool says what it accepts.`,
      ),
  ],
  [
    'not-found',
    () =>
      new NotFoundError(
        'Refine the call: the entity or the declared dependency edge it names is not in the snapshot.',
      ),
  ],
  [
    'proposal-not-stored',
    () =>
      new NotFoundError(
        'Refine the call: no stored proposal has the id it names. `list-proposals` gives the ids.',
      ),
  ],
  [
    'snapshot-not-held',
    () =>
      new NotFoundError(
        'Refine the call: the service no longer holds the snapshot it names. Start again from `get-snapshot`.',
      ),
  ],
  [
    'cursor-gone',
    () =>
      new NotFoundError(
        'Refine the call: the service no longer holds the snapshot of its cursor. Start again from `get-snapshot`, then from the first page.',
      ),
  ],
  [
    'busy',
    ({ retryAfterSeconds = DEFAULT_RETRY_AFTER_SECONDS }) =>
      new ServiceUnavailableError(
        `Wait ${retryAfterSeconds} ${
          retryAfterSeconds === 1 ? 'second' : 'seconds'
        }, then call again: the TARGET service is busy.`,
      ),
  ],
  [
    'timeout',
    () => unavailableForNow('It did not finish the answer in its own time.'),
  ],
  ['no-snapshot', () => unavailableForNow('It has not loaded a snapshot yet.')],
  // The rest is a fault of the installation: the token, the address, the version of the service.
  ['unauthorized', unavailableUntilRepaired],
  ['route-not-found', unavailableUntilRepaired],
  ['method-not-allowed', unavailableUntilRepaired],
  ['body-refused', unavailableUntilRepaired],
  ['internal', unavailableUntilRepaired],
]);

/** The problems of the service that have an error of their own, for the reference page. */
export const PROBLEM_CODES: readonly string[] = [...PROBLEMS.keys()];

const PROBLEM_TYPE = 'urn:target:problem:';

/**
 * How the detail of a refusal begins when its cause is an excluded type, in the words of
 * `crates/target-cli/src/serve/routes/`, `dossier.rs` and `graph.rs`: a test compares. A ref holds no
 * space, so none can write them. The detail is read for this alone, and none of it is repeated:
 * when the words change, the refusal is told without its cause.
 */
const EXCLUDED_TYPE = /^`[A-Za-z]{1,32}`: `\S*` has (the|an) excluded type\b/;

const reasons = new WeakMap<object, string>();

/**
 * Why a call failed, in a few words for the log of the plugin: a code, never an address, a token
 * or a text of the service. It is kept beside the error and not on it, so that no serialization
 * of the error gives it to the caller. Absent for an error this module did not make.
 */
export function failureReason(error: unknown): string | undefined {
  return typeof error === 'object' && error !== null
    ? reasons.get(error)
    : undefined;
}

function withReason(error: Error, reason: string): Error {
  // A stack holds paths of the machine, and Backstage in development serializes it.
  delete error.stack;
  reasons.set(error, reason);
  return error;
}

/** The error of a refusal the service wrote, or none when its document is not one it writes. */
export function errorOfProblem(
  document: unknown,
  retryAfter: string | null,
): Error | undefined {
  if (typeof document !== 'object' || document === null) {
    return undefined;
  }
  const { type, parameter, detail } = document as Record<string, unknown>;
  if (typeof type !== 'string' || !type.startsWith(PROBLEM_TYPE)) {
    return undefined;
  }
  const code = type.slice(PROBLEM_TYPE.length);
  const error = PROBLEMS.get(code)?.({
    // The service names a parameter by a plain word. Anything else is text, and stays here.
    parameter:
      typeof parameter === 'string' && /^[A-Za-z]{1,32}$/.test(parameter)
        ? parameter
        : undefined,
    excludedType: typeof detail === 'string' && EXCLUDED_TYPE.test(detail),
    retryAfterSeconds: /^\d{1,6}$/.test(retryAfter ?? '')
      ? Number(retryAfter)
      : undefined,
  });
  return error && withReason(error, code);
}

/** The error of an answer that is not one of the service. */
export function unusableAnswer(reason: string): Error {
  return withReason(unavailableUntilRepaired(), reason);
}

/** The error of a call whose values, together, are longer than the service reads. */
export function requestTooLong(): Error {
  return withReason(
    new InputError(
      'Refine the call: its values are too long together for one request. Give fewer values, in more than one call.',
    ),
    'request-too-long',
  );
}

/** The error of a call that asked for less and less until its time was over. */
export function tooSlow(parameter: string, limit: number): Error {
  return withReason(
    new InputError(
      `Refine the call: no answer that fits came in time. Ask for less at once, with a smaller \`${parameter}\`: ${limit} or fewer.`,
    ),
    'deadline',
  );
}

/** The error of a caller the policy does not allow. */
export function notAllowed(permission: string): Error {
  return withReason(
    new NotAllowedError(
      `Stop: reading TARGET through the tools needs the permission \`${permission}\`.`,
    ),
    'not-allowed',
  );
}

/**
 * The error of an answer that is over the budget and that nothing shortens further. `route` and
 * what follows it are fixed words of the action: no value of the call is repeated.
 */
export function overBudget(
  size: number,
  budget: number,
  route: string,
  { command, instead }: { command?: string; instead?: string } = {},
): Error {
  return withReason(
    new InputError(
      `Refine the call: its answer holds ${size} characters at its smallest, and a tool gives at most ${budget}. It is whole at the route \`GET ${route}\` of the TARGET service${
        command ? `, and from the command \`${command}\`` : ''
      }.${instead ? ` ${instead}` : ''}`,
    ),
    'over-budget',
  );
}

/** The error given in place of one nobody foresaw. */
export function unexpected(): Error {
  return withReason(unavailableUntilRepaired(), 'unexpected');
}

/** The error of a call that got no whole answer in time. */
export function noAnswerInTime(): Error {
  return withReason(
    unavailableForNow('It did not answer in time.'),
    'no-answer-in-time',
  );
}

/** The error of a connection that was refused, or lost before the end of the answer. */
export function unreachable(cause: unknown): Error {
  const code = systemCode(cause);
  return withReason(
    unavailableForNow('It cannot be reached.'),
    code ? `unreachable: ${code}` : 'unreachable',
  );
}

/** The code of the system, such as `ECONNREFUSED`: the message beside it holds the address. */
function systemCode(error: unknown): string | undefined {
  const { cause } = Object(error) as { cause?: unknown };
  const { code } = Object(cause) as { code?: unknown };
  return typeof code === 'string' && /^[A-Z_]{1,40}$/.test(code)
    ? code
    : undefined;
}
