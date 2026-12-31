---
title: "Spike: the Actions Registry and the MCP Actions backend"
description: Disposable code behind the study of the Actions Registry on Backstage 1.58.0. Never production code.
---

# Spike: the Actions Registry and the MCP Actions backend

Disposable. The study is [docs/explanation/studies/actions-registry-and-mcp.md](../../docs/explanation/studies/actions-registry-and-mcp.md).

- `index.ts`, `app-config.yaml`: a Backstage backend with five actions of a plugin `target`, the
  MCP Actions backend, the guest sign-in, a permission policy, the proxy endpoint of the frontend
  plugin and a second plugin, `caller`, that calls the actions with its own credentials. `DENY=1`
  makes the policy deny. The tokens in the configuration are made up and open nothing.
- `client.mjs PORT`: a standard MCP client as each of eight principals, then the registry endpoint and
  the proxy endpoint called directly, then the second plugin.
- `budget.py BASE_URL TOKEN`: the size of each answer before and after the reduction rule.

The packages were installed outside the repository: `backend-defaults` 0.20.0,
`backend-plugin-api` 1.12.1, `plugin-mcp-actions-backend` 0.2.5, `plugin-auth-backend` 0.32.0,
`plugin-auth-backend-module-guest-provider` 0.2.26, `plugin-permission-backend` 0.7.19,
`plugin-permission-node` 0.11.7, `plugin-proxy-backend` 0.6.21, `better-sqlite3`, `tsx`; the MCP SDK
resolved to 1.32.3. Run with `NODE_ENV=development node --import tsx index.ts --config app-config.yaml`;
a second instance with `DENY=1` takes a second `--config` file that moves its port. The proxy line of
the client needs `TARGET_API_TOKEN=spike-token target serve --listen 127.0.0.1:18471` on any snapshot.
