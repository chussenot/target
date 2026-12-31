---
title: Connect an AI agent
description: Install the TARGET backend plugin in your Backstage, let an agent sign in or hold a token, connect Claude Code, check it, and undo it.
audience: users, maintainers
status: active
updated: 2026-12-31
---

# Connect an AI agent

Let an AI agent read the analysis of TARGET through your own Backstage, with ten read-only
[tools](../reference/agent-tools.md) over MCP.

This was only ever run on the test application of this repository, in [`backstage/`](../../backstage). No other
Backstage has had the plugin: copying the package into another repository, and the steps that undo it, were not run.

## Before you start

- **Backstage 1.58.0**, the release in [`backstage/backstage.json`](../../backstage/backstage.json), with the new
  backend system. The registry the plugin uses is an alpha of Backstage, and no other release was tried
  ([risk R64](../explanation/risks.md)).
- A [running service](run-the-service.md) that the Backstage **backend** can reach, and its `TARGET_API_TOKEN`.
- Agreement that every caller allowed reads the **whole graph** and every stored proposal, whatever its permissions
  in the catalog ([ADR 0008](../explanation/decisions/0008-service-token-visibility.md)).
- Agreement that the **address of your catalog** reaches the agent, and the provider of its model: every answer but
  that of `list-results` holds it, in `snapshot.catalogUrl`. No setting leaves it out.
- `curl` and `jq`, for the check.

## Read the static tokens you already have

Look at `backend.auth.externalAccess` in the configuration of your instance, before you install anything:

| A static token | Once the plugin is installed |
|---|---|
| without `accessRestrictions` | **gets the tools**, and so the whole graph |
| restricted, with `mcp-actions` and `target` in the list | gets the tools |
| restricted, without `target` | gets none |

Restrict each token that should not get them. The permission policy is never asked about a static token, so it cannot
refuse one. The other backend plugins of the instance can call the tools too.

## Install the plugin

1. Get the package. `@internal/backstage-plugin-target-backend` is private and on no registry: copy
   [`plugins/backstage-plugin-target-backend`](../../plugins/backstage-plugin-target-backend) into the `plugins/` directory
   of your repository, where your workspaces find it.

2. Add it to `packages/backend/package.json`, with the MCP Actions backend if you do not have it, and run `yarn install`:

   ```json
   "@backstage/plugin-mcp-actions-backend": "^0.2.5",
   "@internal/backstage-plugin-target-backend": "workspace:^"
   ```

3. Add both to `packages/backend/src/index.ts`:

   ```ts
   backend.add(import('@backstage/plugin-mcp-actions-backend'));
   backend.add(import('@internal/backstage-plugin-target-backend'));
   ```

4. Configure them in `app-config.yaml`. If you already have a list of `pluginSources`, add `target` to it:

   ```yaml
   backend:
     actions:
       pluginSources: [target]

   target:
     baseUrl: http://target.target.svc:8080
     token: ${TARGET_API_TOKEN}

   mcpActions:
     servers:
       target:
         name: TARGET
         description: >-
           The structural analysis of the declared dependencies of the software catalog, read-only.
           Every caller allowed here reads the whole graph, whatever its permissions in the catalog.
         filter:
           include:
             - id: 'target:*'
   ```

   The filter chooses what this one address offers, and gives no protection: the common address
   `/api/mcp-actions/v1`, and each server of yours without a filter, offer the ten tools too.

   The plugin does not go through the proxy: this address and this token stand beside those of the
   [frontend plugin](install-the-plugin.md), if you have it.

5. Set `TARGET_API_TOKEN` in the environment of the backend, from your secret store. Write it in no file.

6. To keep agents away from stored proposals, which hold namespaces, selectors and in-cluster addresses, leave the
   three tools out, under `backend.actions`:

   ```yaml
   backend:
     actions:
       pluginSources: [target]
       filter:
         exclude:
           - id: 'target:list-proposals'
           - id: 'target:get-proposal'
           - id: 'target:list-results'
   ```

7. Restart the backend.

## Choose how the agent authenticates

### The sign-in of a user: recommended, not tested

The agent then acts as a named person, and your permission policy decides. **Nobody has run this with TARGET.** From
the documentation of Backstage, it needs `auth.clientIdMetadataDocuments.enabled: true` and the frontend plugin
`@backstage/plugin-auth`: follow
[MCP Actions Backend](https://backstage.io/docs/ai/mcp-actions). What was run is a call with the token of a user who was
already signed in.

The policy is asked about the permission `target.analysis.read`, exported by the plugin as
`targetAnalysisReadPermission`:

- A user it denies sees no tool. **It closes the tools, not the graph**: with the frontend plugin installed, the same
  user still reads everything through the proxy.
- With `permission.enabled: false`, every signed-in user may use the tools.
- With `permission.enabled: true` and no module of a policy, the backend does not start.

### A static token: tested

It gives the whole graph to whoever holds it, and the policy is not asked. Keep one per agent.

1. Generate it, and keep it in your secret store:

   ```sh
   openssl rand -hex 24
   ```

2. Declare it with its two restrictions, and no name of a permission, which would give no tool. The value comes from the
   environment of the backend, as `TARGET_AGENT_TOKEN`:

   ```yaml
   backend:
     auth:
       externalAccess:
         - type: static
           options:
             token: ${TARGET_AGENT_TOKEN}
             subject: target-agent
           accessRestrictions:
             - plugin: mcp-actions
             - plugin: target
   ```

3. Restart the backend.

## Check it worked

With the token of the agent in `TARGET_AGENT_TOKEN`, and the address of your backend:

```sh
url=https://backstage.example.com/api/mcp-actions/v1/target
auth="Authorization: Bearer $TARGET_AGENT_TOKEN"

curl -sS "$url" -H "$auth" -H 'Content-Type: application/json' \
  -H 'Accept: application/json, text/event-stream' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' \
  | sed -n 's/^data: //p' | jq -r '.result.tools[].name'
```

It prints ten names, from `target.get-snapshot` to `target.list-results`, or seven without the tools on proposals. Then
ask one, which reads the service:

```sh
curl -sS "$url" -H "$auth" -H 'Content-Type: application/json' \
  -H 'Accept: application/json, text/event-stream' \
  -d '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"target.get-snapshot","arguments":{}}}' \
  | sed -n 's/^data: //p' | jq '.result.structuredContent.snapshot.id // .result.content[0].text'
```

It prints the id of the snapshot, or the error.

## Connect Claude Code

1. Write `.mcp.json` in the directory where you start Claude Code. It holds the name of the variable, never the token:

   ```json
   {
     "mcpServers": {
       "target": {
         "type": "http",
         "url": "https://backstage.example.com/api/mcp-actions/v1/target",
         "headers": { "Authorization": "Bearer ${TARGET_AGENT_TOKEN}" }
       }
     }
   }
   ```

2. Set `TARGET_AGENT_TOKEN` in the environment, start `claude` there, and approve the server when it asks.

The model sees the tools as `mcp__target__target_get-snapshot`: the name of the server, then that of the tool with its dot
as `_`.

Claude Code 2.1.358 was run with this configuration, on the address of the test application. The file was given with
`--mcp-config`, which asks for no approval. The approval itself was seen asked, not given. No other client than Claude Code
and the MCP SDK was tried.

An answer near the budget of 30,000 characters costs about 13,000 tokens. The documentation of Claude Code gives a
warning above 10,000 and a limit at 25,000 (`MAX_MCP_OUTPUT_TOKENS`). An agent keeps answers small with a lower `limit`
or `listLimit`.

## Find a call, or a refusal, in the logs

| To find | Look in |
|---|---|
| who called which tool, by the subject of the token or the user, the refused calls included | the audit events `mcp-actions.tool-execution` of the MCP Actions backend, with `status` |
| which snapshot answered, how long it took, why the service gave no answer | the lines `TARGET action answered` and `TARGET action failed` of the plugin `target` |
| a connection without valid credentials | the request log of the backend, `401` |

The plugin sees every static token as `plugin:mcp-actions`. A call refused for the permission or a parameter never
reaches it. A refused call made straight to the endpoint of the registry, without MCP, is not in the audit events.

## What commonly goes wrong

| You see | Do |
|---|---|
| `401` | The token is not one of `externalAccess`, or the variable is not set where the backend or the client runs |
| An empty list of tools | `target` is missing from `pluginSources` or from the restrictions of the token, the restriction names a permission, or the policy denies the user |
| "The TARGET service is unavailable, and calling again does not help" | `target.token` is not the token of the service, or the address is not its own. The reason is in the log of the plugin |
| "It cannot be reached" | The backend does not reach `target.baseUrl` |
| "Not found" for a tool | An `exclude` leaves it out, or the caller is not allowed |

## Undo it

1. Remove the server from the client: delete its entry in `.mcp.json`.
2. Remove the token of the agent from `externalAccess` and from your secret store. This alone stops the agent.
3. Remove `target` and `mcpActions.servers.target` from the configuration, `target` from `pluginSources`, and
   what you added to `exclude`.
4. Remove the line of the plugin in `packages/backend/src/index.ts`, its dependency and its directory. Do the same for the
   MCP Actions backend if you added it for this.
5. Run `yarn install` and restart the backend.

Nothing else changes: the plugin stores nothing, and the service and the frontend plugin do not know it.

Why a static token is granted this way: [ADR 0032](../explanation/decisions/0032-agent-authorization.md).
