---
title: "Spike: the Actions Registry and the MCP Actions backend"
description: Disposable code behind the study of the Actions Registry on Backstage 1.58.0. Never production code.
---

# Spike: the Actions Registry and the MCP Actions backend

Disposable. The study is [docs/explanation/studies/actions-registry-and-mcp.md](../../docs/explanation/studies/actions-registry-and-mcp.md).

- `index.ts`, `app-config.yaml`: a Backstage backend with three actions of a plugin `target`, the
  MCP Actions backend, the guest sign-in and a permission policy. `DENY=1` makes the policy deny.
  The tokens in the configuration are made up and open nothing.
- `client.mjs PORT`: a standard MCP client, as each principal, then the registry called directly.
- `budget.py BASE_URL TOKEN`: the size of each answer before and after the reduction rule.

The packages were installed outside the repository: `backend-defaults` 0.20.0,
`backend-plugin-api` 1.12.1, `plugin-mcp-actions-backend` 0.2.5, `plugin-auth-backend` 0.32.0,
`plugin-auth-backend-module-guest-provider` 0.2.26, `plugin-permission-backend` 0.7.19,
`plugin-permission-node` 0.11.7, `better-sqlite3`, `tsx`; the MCP SDK resolved to 1.32.3.
Run with `NODE_ENV=development node --import tsx index.ts --config app-config.yaml`.
