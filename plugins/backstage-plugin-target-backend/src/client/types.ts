// What the client is typed by. Every shape comes from ./generated/openapi.ts, which `yarn types`
// writes from openapi/target.openapi.json: nothing here describes a field.
import type { paths } from './generated/openapi';

/**
 * The routes the client reads. Left out: the package of a proposal, which no tool gives
 * (change brief §5.8), and the OpenAPI document.
 */
export type Route = Exclude<
  keyof paths,
  '/api/v1/openapi.json' | '/api/v1/proposal/package'
>;

/** The query of a route. `format` is left out: the client reads JSON. */
export type QueryOf<R extends Route> = Omit<
  NonNullable<paths[R]['get']['parameters']['query']>,
  'format'
>;

/** The JSON document a route answers with. */
export type AnswerOf<R extends Route> =
  paths[R]['get']['responses'][200]['content']['application/json'];
