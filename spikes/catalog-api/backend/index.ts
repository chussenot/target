// Disposable spike backend (Backstage 1.58.0). Copied into packages/backend/src of a scratch app.
import { createBackend } from '@backstage/backend-defaults';
import spikeProvider from './spikeProvider';
import spikePolicy from './spikePolicy';

const backend = createBackend();
backend.add(import('@backstage/plugin-catalog-backend'));
backend.add(import('@backstage/plugin-catalog-backend-module-logs'));
backend.add(import('@backstage/plugin-permission-backend'));
backend.add(import('@backstage/plugin-auth-backend'));
backend.add(import('@backstage/plugin-auth-backend-module-guest-provider'));
backend.add(spikePolicy);
backend.add(spikeProvider);
backend.start();
