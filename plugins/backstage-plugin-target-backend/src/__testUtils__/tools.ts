import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { mockCredentials, mockServices } from '@backstage/backend-test-utils';
import { actionsRegistryServiceMock } from '@backstage/backend-test-utils/alpha';
import { AuthorizeResult } from '@backstage/plugin-permission-common';
import { registerActions } from '../actions';

const REPOSITORY = resolve(__dirname, '../../../..');

/** An answer of the service, recorded by `scripts/record_plugin_responses.sh`. */
export function recorded(name: string): any {
  return JSON.parse(
    readFileSync(
      resolve(
        REPOSITORY,
        'plugins/backstage-plugin-target/src/__testUtils__/recorded',
        `${name}.json`,
      ),
      'utf8',
    ),
  );
}

/** What stands at a path such as `data.findings[0].findings`. */
export function at(document: any, path: string): any {
  return path
    .split(/[.[\]]+/)
    .filter(Boolean)
    .reduce((value, name) => value[name], document);
}

/** One parameter of a route, as the OpenAPI document describes it. */
export function documented(route: string, parameter: string): any {
  const { paths } = JSON.parse(
    readFileSync(resolve(REPOSITORY, 'openapi/target.openapi.json'), 'utf8'),
  );
  return paths[route].get.parameters.find(
    ({ name }: { name: string }) => name === parameter,
  ).schema;
}

/** Every action of the plugin over a client that answers what the test says. */
export function tools(answer: (route: string, query: any) => unknown) {
  const logger = mockServices.logger.mock();
  const registry = actionsRegistryServiceMock({ logger });
  const client = jest.fn(async (route: string, query: any) =>
    answer(route, query),
  );
  registerActions({
    registry,
    permissions: mockServices.permissions({ result: AuthorizeResult.ALLOW }),
    client: client as any,
  });
  const credentials = mockCredentials.user();
  return {
    client,
    logger,
    /** The answer of one tool. */
    async call(name: string, input: object = {}): Promise<any> {
      const { output } = await registry.invoke({
        id: `test:${name}`,
        input: input as any,
        credentials,
      });
      return output;
    },
    async description(name: string): Promise<string> {
      const { actions } = await registry.list();
      return actions.find(action => action.name === name)!.description;
    },
  };
}
