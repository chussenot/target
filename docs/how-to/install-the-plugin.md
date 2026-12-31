---
title: Install the plugin in your Backstage
description: Add the TARGET page to a Backstage app of yours, with a proxy entry that keeps the token on the server.
audience: users, maintainers
status: active
updated: 2026-12-31
---

# Install the plugin in your Backstage

Show the Targets view and the Topology Explorer in your own Backstage.

These steps were not run on a Backstage other than the test application of this repository, in
[`backstage/`](../../backstage), which is configured this way.

## Before you start

- An app on the **new frontend system**, Backstage 1.58, the release in
  [`backstage/backstage.json`](../../backstage/backstage.json). An older app is
  [risk R7](../explanation/risks.md).
- A [running service](run-the-service.md) that the Backstage **backend** can reach, and its token.
- Agreement that every signed-in user sees the whole graph
  ([ADR 0008](../explanation/decisions/0008-service-token-visibility.md)).

## Steps

1. Get the package. `@internal/backstage-plugin-target` is private and on no registry: copy
   [`plugins/backstage-plugin-target`](../../plugins/backstage-plugin-target) into the `plugins/`
   directory of your repository, where your workspaces find it.

2. Add it to the dependencies of your app, in `packages/app/package.json`, and install:

   ```json
   "@internal/backstage-plugin-target": "workspace:^"
   ```

   ```sh
   yarn install
   ```

3. Let the app find the plugins among its dependencies, in `app-config.yaml`:

   ```yaml
   app:
     packages: all
   ```

4. Add the proxy entry, in the same file. The path must be `/target`; the address is that of your
   service:

   ```yaml
   proxy:
     endpoints:
       '/target':
         target: http://target.target.svc:8080
         credentials: require
         allowedMethods: ['GET']
         headers:
           Authorization: Bearer ${TARGET_API_TOKEN}
   ```

5. Set `TARGET_API_TOKEN` in the environment of the Backstage backend, from your secret store, with
   the value the service has. Write it in no file.

6. Build the app and restart the backend.

## Check it worked

1. The navigation has an entry "TARGET", and `/target` opens the Targets view with the id of the
   snapshot.
2. In the browser's network panel, the requests go to `/api/proxy/target/…` of your Backstage.
   None goes to the service, and `TARGET_API_TOKEN` is in none of them: the browser sends the
   user's own Backstage credentials.

## What commonly goes wrong

| The view says | Do |
|---|---|
| "Access was refused" | The user is not signed in, or the token of the backend is not that of the service |
| "TARGET is unavailable" | The backend cannot reach the address of step 4, or no snapshot is served yet: [Troubleshoot](troubleshoot.md) |
| No entry in the navigation | The package is not a dependency of the app, or `app.packages` is not `all` |

The routes and extensions: [The plugin](../reference/plugin.md). To let an AI agent read the same analysis:
[Connect an AI agent](connect-an-agent.md).
