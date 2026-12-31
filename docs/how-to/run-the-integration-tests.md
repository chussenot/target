---
title: Run the integration tests
description: Run the live test, the browser test, the agent tools test, the smoke test and the Litmus run, which mise run check leaves out, and read a failure.
audience: contributors
status: active
updated: 2026-12-31
---

# Run the integration tests

Five tests start real services, so `mise run check` leaves them out. Run the one your change
touches:

| You changed | Run | Takes |
|---|---|---|
| the catalog client, the normalization, the coverage | `mise run live-test` | about 30 s |
| the plugin, the HTTP API, the proxy | `mise run e2e` | about a minute |
| the backend plugin, the tools for agents, the HTTP API | `mise run mcp-test` | about a minute |
| the image, the manifests, what the service writes | `mise run smoke` | about a minute once the image is built, several minutes before |
| the export for Litmus, the reading of a result, the pinned Litmus | `mise run litmus-run` | about six minutes |

Each builds what it needs, prints one line per check, stops at the first that fails, and stops
what it started when it ends. CI runs the first three. **Nobody runs the other two for you.**

## Live test

`target` against a real Backstage catalog.

1. Once, and after a change of `backstage/`: `mise run backstage`.
2. Free port `7007`.
3. Run it:

   ```bash
   mise run live-test
   ```

It passed when no line starts with `FAIL` and the exit status is 0. To keep the log of the
backend and the output of every `target` run:

```bash
LIVE_TEST_KEEP=1 mise run live-test    # prints the directory it kept
```

On a slow machine, `the backend starts` can fail on its time limit: raise it with
`LIVE_TEST_START_TIMEOUT=600`, in seconds.

## Browser test

Chromium, the Backstage proxy and `target serve`.

1. Once: `mise run backstage`, then the browser:

   ```bash
   yarn playwright install --with-deps chromium
   ```

2. Free ports `7007` and `8792` (`E2E_TARGET_PORT` changes the second).
3. Run it, whole or in part:

   ```bash
   mise run e2e
   mise run e2e -- --grep Unauthorized
   ```

Playwright names the test that failed and the line of its expectation; the names are those of
the scenarios of spec `topology-visualization`. `E2E_KEEP=1` keeps the logs of the backend, of
`target serve` and of Playwright. There is no screenshot and no trace: to look at the page,
[run the plugin in a browser](run-the-plugin-in-a-browser.md).

## Agent tools test

A standard MCP client, the Backstage test application with the backend plugin, and `target serve`.

1. Once, and after a change of `backstage/`: `mise run backstage`.
2. Free ports `7017` and `8797` (`MCP_BACKEND_PORT` and `MCP_TARGET_PORT` change them).
3. Run it:

   ```bash
   mise run mcp-test
   ```

`MCP_KEEP=1` keeps the logs of the backend, of `target serve` and of the catalog.

## Smoke test

The image and the manifests, on a kind cluster.

1. Start Docker.
2. Run it:

   ```bash
   mise run smoke
   ```

It starts the cluster if there is none, and removes it if it started it. To look inside after a
failure, keep everything, then remove it yourself:

```bash
SMOKE_KEEP=1 mise run smoke
kubectl --context kind-target --namespace target-smoke get pods
kubectl --context kind-target delete namespace target-smoke
```

The test refuses to start while the namespace of a kept run is there. `SMOKE_TIMEOUT`, in
seconds, bounds each wait.

## Litmus run

An exported package under the pinned Litmus, on a kind cluster the test creates and deletes.

1. Start Docker. When `mise run litmus -- up` made a cluster, remove it: `mise run litmus -- down`.
2. Run it, and keep the ChaosResults, the engines and the logs if you want to read them:

   ```bash
   mise run litmus-run -- --output litmus-run-files
   ```

The run on one replica passes whatever its reading is: read it in the output.

## When a port is taken

`something already listens on http://127.0.0.1:7007` means that another Backstage runs, often
one you started with `mise run demo` or `mise run backstage-start`. Stop it: the test never
stops what it did not start.

What each test checks, line by line: [live test](../reference/harness.md#live-test),
[browser test](../reference/harness.md#end-to-end-browser-test),
[agent tools test](../reference/harness.md#end-to-end-test-of-the-tools-for-agents),
[smoke test](../reference/harness.md#deployment-smoke-test),
[Litmus run](../reference/harness.md#full-run-of-a-package).
