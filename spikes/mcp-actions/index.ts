import { createBackend } from '@backstage/backend-defaults';
import { createBackendPlugin, createBackendModule, coreServices } from '@backstage/backend-plugin-api';
import { actionsRegistryServiceRef, actionsServiceRef } from '@backstage/backend-plugin-api/alpha';
import { createPermission, AuthorizeResult } from '@backstage/plugin-permission-common';
import { policyExtensionPoint } from '@backstage/plugin-permission-node/alpha';
import { InputError, NotFoundError, NotAllowedError, ServiceUnavailableError } from '@backstage/errors';

const read = createPermission({ name: 'target.analysis.read', attributes: { action: 'read' } });

const target = createBackendPlugin({ pluginId: 'target', register(env) { env.registerInit({
  deps: { reg: actionsRegistryServiceRef, permissions: coreServices.permissions, auditor: coreServices.auditor },
  async init({ reg, permissions, auditor }) {
    const mk = (name: string, hidden: boolean, fn: (c: any) => Promise<any>) => reg.register({
      name, title: name, description: 'spike ' + name,
      attributes: { readOnly: true, idempotent: true, destructive: false },
      ...(hidden ? { visibilityPermission: read } : {}),
      schema: {
        input: z => z.object({ e: z.string().optional().describe('which error') }).strict(),
        output: z => z.object({}).passthrough(),
      },
      action: async c => {
        const event = await auditor.createEvent({ eventId: 'action-call', meta: { action: name } });
        const output = await fn(c);
        await event.success();
        return { output };
      } });
    // What an action receives, behind the visibility permission.
    mk('who', true, async c => ({ keys: Object.keys(c), principal: c.credentials.principal }));
    // The permission checked by the action itself, without the visibility permission.
    mk('checked', false, async c => {
      const [decision] = await permissions.authorize([{ permission: read }], { credentials: c.credentials });
      if (decision.result !== AuthorizeResult.ALLOW) throw new NotAllowedError('reading TARGET needs target.analysis.read');
      return { result: decision.result }; });
    // The other choice of Gate 4, decision 1: refuse a caller that is not a user.
    mk('usersonly', true, async c => {
      if (c.credentials.principal.type !== 'user') throw new NotAllowedError('users only');
      return { user: c.credentials.principal.userEntityRef }; });
    // Left out by `backend.actions.filter.exclude` of the configuration.
    mk('excluded', false, async () => ({}));
    mk('fail', true, async c => { switch (c.input.e) {
      case 'input': throw new InputError('msg');
      case 'notfound': throw new NotFoundError('msg');
      case 'busy': throw new ServiceUnavailableError('busy: wait 2 seconds');
      case 'plain': throw new Error('secret http://10.0.0.1 leaked?');
      default: return { big: 'x'.repeat(60000) }; } });
  } }); } });

// Another backend plugin of the same instance, calling the actions with its own credentials.
const caller = createBackendPlugin({ pluginId: 'caller', register(env) { env.registerInit({
  deps: { actions: actionsServiceRef, auth: coreServices.auth, http: coreServices.httpRouter },
  async init({ actions, auth, http }) {
    http.addAuthPolicy({ path: '/run', allow: 'unauthenticated' });
    http.use(async (request: any, response: any, next: any) => {
      if (request.path !== '/run') return next();
      const credentials = await auth.getOwnServiceCredentials();
      const report: any = { as: credentials.principal };
      try { report.listed = (await actions.list({ credentials })).actions.map(action => action.id); }
      catch (error) { report.listed = String(error); }
      for (const id of ['target:who', 'target:checked']) {
        try { report[id] = (await actions.invoke({ id, input: {}, credentials })).output; }
        catch (error) { report[id] = String(error); }
      }
      response.json(report);
    });
  } }); } });

// One policy for every permission: DENY=1 makes it deny.
const policy = createBackendModule({ pluginId: 'permission', moduleId: 'spike', register(env) { env.registerInit({
  deps: { p: policyExtensionPoint }, async init({ p }) { p.setPolicy({ async handle(request: any, user: any) {
    console.log('POLICY', request.permission.name, user?.info?.userEntityRef);
    return { result: process.env.DENY ? AuthorizeResult.DENY : AuthorizeResult.ALLOW }; } }); } }); } });

const backend = createBackend();
backend.add(import('@backstage/plugin-auth-backend'));
backend.add(import('@backstage/plugin-auth-backend-module-guest-provider'));
backend.add(import('@backstage/plugin-mcp-actions-backend'));
backend.add(import('@backstage/plugin-permission-backend'));
backend.add(import('@backstage/plugin-proxy-backend'));
backend.add(policy);
backend.add(target);
backend.add(caller);
backend.start();
