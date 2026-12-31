import { createBackend } from '@backstage/backend-defaults';
import { createBackendPlugin, createBackendModule, coreServices } from '@backstage/backend-plugin-api';
import { actionsRegistryServiceRef } from '@backstage/backend-plugin-api/alpha';
import { createPermission, AuthorizeResult } from '@backstage/plugin-permission-common';
import { policyExtensionPoint } from '@backstage/plugin-permission-node/alpha';
import { InputError, NotFoundError, NotAllowedError, ServiceUnavailableError } from '@backstage/errors';
const read = createPermission({ name: 'target.analysis.read', attributes: { action: 'read' } });
const target = createBackendPlugin({ pluginId: 'target', register(env) { env.registerInit({
  deps: { reg: actionsRegistryServiceRef, permissions: coreServices.permissions, auditor: coreServices.auditor },
  async init({ reg, permissions, auditor }) {
    const mk = (name: string, vis: boolean, fn: (c: any) => Promise<any>) => reg.register({
      name, title: name, description: 'spike ' + name, attributes: { readOnly: true, idempotent: true, destructive: false },
      ...(vis ? { visibilityPermission: read } : {}),
      schema: { input: z => z.object({ e: z.string().optional().describe('which error') }).strict(), output: z => z.object({}).passthrough() },
      action: async c => {
        const ev = await auditor.createEvent({ eventId: 'action-call', meta: { action: name } });
        const out = await fn(c); await ev.success(); return { output: out };
      } });
    mk('who', true, async c => ({ keys: Object.keys(c), principal: c.credentials.principal }));
    mk('checked', false, async c => {
      const [d] = await permissions.authorize([{ permission: read }], { credentials: c.credentials });
      if (d.result !== AuthorizeResult.ALLOW) throw new NotAllowedError('reading TARGET needs target.analysis.read');
      return { d }; });
    mk('fail', true, async c => { const m = 'msg'; switch (c.input.e) {
      case 'input': throw new InputError(m); case 'notfound': throw new NotFoundError(m);
      case 'busy': throw new ServiceUnavailableError('busy: wait 2 seconds');
      case 'plain': throw new Error('secret http://10.0.0.1 leaked?'); default: return { big: 'x'.repeat(60000) }; } });
  } }); } });
const policy = createBackendModule({ pluginId: 'permission', moduleId: 'spike', register(env) { env.registerInit({
  deps: { p: policyExtensionPoint }, async init({ p }) { p.setPolicy({ async handle(req: any, user: any) {
    console.log('POLICY', req.permission.name, user?.info?.userEntityRef);
    return { result: process.env.DENY ? AuthorizeResult.DENY : AuthorizeResult.ALLOW }; } }); } }); } });
const b = createBackend();
b.add(import('@backstage/plugin-auth-backend')); b.add(import('@backstage/plugin-auth-backend-module-guest-provider'));
b.add(import('@backstage/plugin-mcp-actions-backend')); b.add(import('@backstage/plugin-permission-backend'));
b.add(policy); b.add(target); b.start();
