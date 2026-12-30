---
title: Run the plugin in a browser
description: Start target serve on a fixture and the Backstage test application in front of it, and open the two views.
audience: contributors
status: active
updated: 2026-12-30
---

# Run the plugin in a browser

`target serve` on a fixture, behind the proxy of the test application.

## Before you start

The `target` binary on your path ([Install and build](install-and-build.md)), and
`mise run backstage` done once, for the Node dependencies and the build of `backstage/`.
Ports `8080` and `7007` of the loopback address must be free.

## Steps

1. Start the service and the application:

   ```bash
   export TARGET_API_TOKEN=local-api-token          # the same value for both processes
   export TARGET_DATA_DIR="$(mktemp -d)"
   target ingest --from-file fixtures/shared-database
   target serve --listen 127.0.0.1:8080 &
   TARGET_CATALOG_TOKEN=local-dev-token mise run backstage-start
   ```

2. Open `http://127.0.0.1:7007/target`, entering as a guest.

3. After a change of the plugin, run `mise run backstage` and start the application again:
   the backend serves the application as it was built when the backend started.

4. Stop the application with Ctrl-C, then the service you started in the background:

   ```bash
   kill %1
   ```

What to look at in the two views: [Run the demo](run-the-demo.md#slice-4-backstage-plugin),
"Slice 4". What the test application is made of:
[Development harness](../reference/harness.md#backstage-test-application). The same path
without a hand on the keyboard is `mise run e2e`.
