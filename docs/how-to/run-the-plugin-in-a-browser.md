---
title: Run the plugin in a browser
description: See a change of the plugin in the Backstage test application, in front of target serve on a fixture of your choice.
audience: contributors
status: active
updated: 2026-12-30
---

# Run the plugin in a browser

See a change of the plugin in a real browser, with `target serve` on a fixture behind the proxy of
the test application. To discover the two views first, take the lesson
[See it in Backstage](../tutorials/05-see-it-in-backstage.md).

## Before you start

The `target` binary on your path ([Install and build](install-and-build.md)), and
`mise run backstage` done once, for the Node dependencies and the build of `backstage/`.
Ports `8080` and `7007` of the loopback address must be free.

## Steps

1. Start the service, on the fixture that shows your change, and the application:

   ```bash
   export TARGET_API_TOKEN=local-api-token          # the same value for both processes
   export TARGET_DATA_DIR="$(mktemp -d)"
   target ingest --from-file fixtures/backstage/shared-database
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

What each view should show on `shared-database`:
[See it in Backstage](../tutorials/05-see-it-in-backstage.md#3-open-the-targets-view), steps 3 to 7.
The same path without a hand on the keyboard:
[the browser test](run-the-integration-tests.md#browser-test).

What the test application is made of:
[Development harness](../reference/harness.md#backstage-test-application). The source of the
plugin: [its README](../../plugins/backstage-plugin-target/README.md). Why it goes through the
proxy: [ADR 0003](../explanation/decisions/0003-plugin-and-proxy.md).
