// plugins/target/dev/index.tsx. createDevApp disables sign-in, so fetchApi has no
// Backstage token and a `credentials: require` proxy answers 401. Put guest sign-in back.
import { SignInPage } from '@backstage/core-components';
import { createFrontendModule } from '@backstage/frontend-plugin-api';
import { createDevApp } from '@backstage/frontend-dev-utils';
import { SignInPageBlueprint } from '@backstage/plugin-app-react';

import plugin from '../src';

const guestSignIn = createFrontendModule({
  pluginId: 'app',
  extensions: [
    SignInPageBlueprint.make({
      params: {
        loader: async () => props => <SignInPage {...props} providers={['guest']} />,
      },
    }),
  ],
});

createDevApp({ features: [plugin, guestSignIn] });
