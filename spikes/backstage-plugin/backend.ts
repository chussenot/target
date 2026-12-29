// Smallest backend that exercises the real proxy path: proxy + guest auth.
// In a scaffolded app, use it in place of packages/backend/src/index.ts.
import { createBackend } from '@backstage/backend-defaults';

const backend = createBackend();
backend.add(import('@backstage/plugin-proxy-backend'));
backend.add(import('@backstage/plugin-auth-backend'));
backend.add(import('@backstage/plugin-auth-backend-module-guest-provider'));
backend.start();
