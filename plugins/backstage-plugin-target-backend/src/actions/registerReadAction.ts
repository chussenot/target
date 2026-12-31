import type {
  BackstageCredentials,
  BackstagePrincipalTypes,
  LoggerService,
  PermissionsService,
} from '@backstage/backend-plugin-api';
import type {
  ActionsRegistryActionOptions,
  ActionsRegistryService,
} from '@backstage/backend-plugin-api/alpha';
import { AuthorizeResult } from '@backstage/plugin-permission-common';
import {
  failureReason,
  notAllowed,
  overBudget,
  tooSlow,
  unexpected,
  type AnswerOf,
  type QueryOf,
  type Route,
  type TargetClient,
} from '../client';
import { targetAnalysisReadPermission } from '../permissions';
import { asSnapshotId, strictParameters } from './parameters';
import { BUDGET, withinBudget, type Cut, type Limit, type Output } from './reduction';

/**
 * How long a call may take in all. Halving a limit can ask the route seven times, and an MCP
 * client waits 60 seconds by default: past them nobody reads the answer. The first request keeps
 * the time of the client of the service, which is shorter.
 */
export const DEADLINE_MS = 50_000;

/** The schema library as the registry hands it to an action: this package depends on none. */
export type Zod = Parameters<
  ActionsRegistryActionOptions<any, any>['schema']['input']
>[0];
export type InputSchema = ReturnType<Zod['object']>;

/** One action: what an agent reads of it, and the one route that answers it. */
export interface ReadAction<R extends Route, I extends InputSchema> {
  name: string;
  title: string;
  /**
   * All an agent reads before it chooses: what the action answers, what it returns, what it does
   * not say, and which other action to use instead. At most 4,000 characters.
   */
  description: string;
  /**
   * The parameters, each with a description. An unknown one is refused without a word here. The
   * message of a refusal starts with "Refine the call": the registry gives it to the caller.
   */
  parameters: (z: Zod) => I;
  /**
   * Why the parameters, each valid, do not go together, for a rule on several of them: a message
   * that starts with "Refine the call". The schema an agent reads cannot say it.
   */
  together?: (input: I['_output']) => string | undefined;
  route: R;
  /** The parameters of the route. `limit` is the limit that applies, which the budget may lower. */
  query: (input: I['_output'], limit: number) => QueryOf<R>;
  /** The parameter that bounds the lists of the answer. Without it, the answer is never shortened. */
  limitedBy?: Limit['parameter'];
  /**
   * What the caller gets of the answer. Without it, the whole answer. It leaves members out and
   * cuts lists the route gave whole, each recorded in `cut`; it computes and reorders nothing.
   */
  reduce?: (answer: AnswerOf<R>, limit: number, cut: Cut[]) => Output;
  /** The command that prints the same document whole, when there is one. */
  command?: string;
  /**
   * What an agent can still read when the answer is over the budget: a whole sentence, fixed,
   * that names other actions.
   */
  instead?: string;
}

export interface ReadActionServices {
  registry: ActionsRegistryService;
  permissions: PermissionsService;
  client: TargetClient;
  /** For the tests. */
  deadlineMs?: number;
}

/**
 * Registers an action. This function is the only one that does, so every action is read-only,
 * is closed by the permission, refuses an unknown parameter and leaves one record a call.
 */
export function registerReadAction<R extends Route, I extends InputSchema>(
  services: ReadActionServices,
  action: ReadAction<R, I>,
): void {
  const { registry, permissions, client, deadlineMs = DEADLINE_MS } = services;
  const { name, title, description, parameters, together } = action;

  registry.register({
    name,
    title,
    description,
    attributes: { readOnly: true, destructive: false, idempotent: true },
    // The registry hides the action from a user without it, and refuses the call.
    visibilityPermission: targetAnalysisReadPermission,
    schema: {
      input: z => strictParameters(z, name, parameters(z), together),
      // The types come from the OpenAPI document, and MCP does not send this schema (ADR 0033).
      output: z => z.object({}).passthrough(),
    },
    action: async ({ input, credentials, logger }) => {
      const deadline = AbortSignal.timeout(deadlineMs);
      const record = startRecord(logger, name, credentials);
      try {
        // A second time: the registry is an alpha, and may stop asking.
        const [decision] = await permissions.authorize(
          [{ permission: targetAnalysisReadPermission }],
          { credentials },
        );
        if (decision.result !== AuthorizeResult.ALLOW) {
          throw notAllowed(targetAnalysisReadPermission.name);
        }
        const output = await answerOf(client, action, input, deadline);
        record.answered(snapshotOf(output));
        return { output };
      } catch (error) {
        // An error that is not one of ours may hold anything: it is replaced.
        const refusal = failureReason(error) ? error : unexpected();
        record.failed(input.snapshot, failureReason(refusal));
        throw refusal;
      }
    },
  });
}

/** The answer under the budget. The route is asked again only when the limit changes its query. */
async function answerOf<R extends Route, I extends InputSchema>(
  client: TargetClient,
  { route, query, limitedBy, reduce, command, instead }: ReadAction<R, I>,
  input: I['_output'],
  deadline: AbortSignal,
): Promise<Output> {
  let asked: string | undefined;
  let answer: AnswerOf<R>;
  const fitted = await withinBudget(
    async limit => {
      const parameters = query(input, limit);
      if (asked !== JSON.stringify(parameters)) {
        answer = await client(route, parameters, deadline).catch(error => {
          // The first request ends by its own time: this one is what halving had left.
          throw limitedBy && deadline.aborted
            ? tooSlow(limitedBy, limit)
            : error;
        });
        asked = JSON.stringify(parameters);
      }
      const cut: Cut[] = [];
      return {
        output: reduce ? reduce(answer, limit, cut) : (answer as Output),
        cut,
      };
    },
    limitedBy && { parameter: limitedBy, asked: input[limitedBy] },
  );
  if ('size' in fitted) {
    throw overBudget(fitted.size, BUDGET, route, { command, instead });
  }
  return fitted.output;
}

function snapshotOf(answer: unknown): unknown {
  const { snapshot } = Object(answer) as { snapshot?: unknown };
  return (Object(snapshot) as { id?: unknown }).id;
}

/**
 * The record of one call. It names no parameter but the snapshot, and that one only when it is an
 * id: the one that answered or, of a call that failed, the one it asked for.
 */
function startRecord(
  logger: LoggerService,
  action: string,
  credentials: BackstageCredentials,
) {
  const start = performance.now();
  const fields = (snapshot: unknown) => {
    const id = asSnapshotId(snapshot);
    return {
      action,
      principal: principalOf(credentials),
      ...(id && { snapshot: id }),
      durationMs: Math.round(performance.now() - start),
    };
  };
  return {
    answered(snapshot: unknown) {
      logger.info('TARGET action answered', fields(snapshot));
    },
    failed(snapshot: unknown, reason = 'unexpected') {
      logger.warn('TARGET action failed', { ...fields(snapshot), reason });
    },
  };
}

/**
 * The caller as the plugin sees it. Behind a static token that is the MCP backend: the subject of
 * the token is in the audit events of that backend only (ADR 0032).
 */
function principalOf(credentials: BackstageCredentials): string {
  const principal = credentials.principal as
    | BackstagePrincipalTypes['user']
    | BackstagePrincipalTypes['service']
    | BackstagePrincipalTypes['none'];
  switch (principal.type) {
    case 'user':
      return principal.userEntityRef;
    case 'service':
      return principal.subject;
    default:
      return 'none';
  }
}
