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
  unexpected,
  type AnswerOf,
  type QueryOf,
  type Route,
  type TargetClient,
} from '../client';
import { targetAnalysisReadPermission } from '../permissions';
import { asSnapshotId } from './parameters';

/** The schema library as the registry hands it to an action: this package depends on none. */
export type Zod = Parameters<
  ActionsRegistryActionOptions<any, any>['schema']['input']
>[0];
type InputSchema = ReturnType<Zod['object']>;

type Output = Record<string, unknown>;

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
  route: R;
  query: (input: I['_output']) => QueryOf<R>;
  /** What the caller gets of the answer. Without it, the whole answer. */
  reduce?: (answer: AnswerOf<R>, input: I['_output']) => Output;
}

export interface ReadActionServices {
  registry: ActionsRegistryService;
  permissions: PermissionsService;
  client: TargetClient;
}

/**
 * Registers an action. This function is the only one that does, so every action is read-only,
 * is closed by the permission, refuses an unknown parameter and leaves one record a call.
 */
export function registerReadAction<R extends Route, I extends InputSchema>(
  services: ReadActionServices,
  action: ReadAction<R, I>,
): void {
  const { registry, permissions, client } = services;
  const { name, title, description, parameters, route, query, reduce } = action;

  registry.register({
    name,
    title,
    description,
    attributes: { readOnly: true, destructive: false, idempotent: true },
    // The registry hides the action from a user without it, and refuses the call.
    visibilityPermission: targetAnalysisReadPermission,
    schema: {
      input: z =>
        parameters(z).strict('Refine the call: it has an unknown parameter.'),
      // The types come from the OpenAPI document, and MCP does not send this schema (ADR 0033).
      output: z => z.object({}).passthrough(),
    },
    action: async ({ input, credentials, logger }) => {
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
        const answer = await client(route, query(input));
        const output = reduce ? reduce(answer, input) : (answer as Output);
        record.answered(snapshotOf(answer));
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
