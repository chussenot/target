---
title: "Spike 6: Backstage plugin"
description: Frontend plugin conventions on Backstage 1.58.0, the proxy path proved end to end, and what Catalog Graph already does.
status: complete
updated: 2026-12-29
---

# Backstage plugin

## Question

What are the plugin conventions on the pinned release, how does a plugin call a proxy endpoint,
what is the lightest development setup, what does Catalog Graph do, and does Backstage publish
agent skills?

## Method

Scaffolded an app with `@backstage/create-app` 0.9.5, added a plugin with
`yarn new --select frontend-plugin`, and ran a backend containing only proxy, auth and the guest
provider (no catalog) against a logging stub. Probed with curl and headless Chromium. Code:
`spikes/backstage-plugin/`.

## Evidence

**Pinned: Backstage 1.58.0** (release manifest `versions.backstage.io/v1/tags/main`):
`frontend-plugin-api` 1.1.0, `frontend-defaults` 0.5.9, `frontend-dev-utils` 1.0.1, `cli` 0.37.0,
`plugin-proxy-backend` 0.6.21, `plugin-catalog-graph` 0.7.0, React 18.3.1, Yarn 4.13.0.

**Node.** `create-app` refused Node 22.24.0: the generated app requires `^24.15.0 || ^26.13.0`.
Everything here ran on Node 24.24.0.

Conventions, run or read in the installed packages:

- `createFrontendPlugin({ pluginId, title, icon, extensions, routes })`, default export.
- `PageBlueprint.make({ params: { path, routeRef, loader } })`. No `NavItemBlueprint` is exported;
  the sidebar entry came from the plugin's title and icon (seen in the dev app, not in a full app).
- With `app.packages: all`, adding the package to the app's dependencies installs it (read).
- Proxy call: `const base = await discovery.getBaseUrl('proxy')`, then
  `fetchApi.fetch(base + '/target/api/v1/...')`, with `discoveryApiRef` and `fetchApiRef` from
  `@backstage/frontend-plugin-api`. `fetchApi` adds the user's Backstage token.

**Proxy path (run).** Config: `credentials: require`, `allowedMethods: ['GET']`,
`headers.Authorization: Bearer ${TARGET_API_TOKEN}`.

| Request | Status | Reached stub |
|---|---|---|
| Browser, signed in as guest, GET | 200 | yes |
| Browser, no sign-in, GET | 401 `Missing credentials` | no |
| curl, anonymous GET / POST | 401 / 401 | no |
| curl, invalid token GET | 401 `Illegal token` | no |
| curl, guest token GET | 200 | yes |
| curl, guest token POST, PUT, PATCH, DELETE, HEAD, OPTIONS | 404 | no |

The stub saw `Authorization: Bearer <configured token>`, not the user's token; a `Cookie` and a
custom header sent by curl were stripped. A refused method is a **404, not 405** (the proxy
middleware passes it on). 401 bodies included stack traces in this development run.
Read, not run: setting `backend.auth.dangerouslyDisableDefaultAuthPolicy` removes the proxy's
authentication requirement.

**Guest auth in development.** `auth.providers.guest: {}` plus
`plugin-auth-backend-module-guest-provider`; a token comes from `POST /api/auth/guest/refresh`.
**Trap:** `createDevApp` from `frontend-dev-utils` disables the sign-in page, so the generated
plugin dev app sends no token and gets 401. Adding a `SignInPageBlueprint` module with
`providers={['guest']}` fixed it (`spikes/backstage-plugin/plugin/dev-index.tsx`).

**Lightest setup.** `yarn start` in the plugin directory, plus a three-plugin backend with
`better-sqlite3` in memory, plus a stub or `target serve`. No Docker, PostgreSQL or catalog.

**Catalog Graph (source read, `node_modules/@backstage/plugin-catalog-graph/dist`).** A page
`/catalog-graph` and an entity card `entity-card:catalog-graph/relations`. From root entity refs
it walks `entity.relations` breadth-first in the browser, fetching with `getEntitiesByRefs` per
level, up to `maxDepth` (default unlimited), filtered by kind and relation type, with direction,
curve and merge options. It draws with `DependencyGraph` (dagre, SVG). It reads every relation
alike, ownership and containment included, and computes no metric, impact set, cycle report or
catalog-wide view; without a root it shows no graph.

**What TARGET adds.** Catalog Graph answers "what is around this entity?". TARGET answers "which
entities should we look at first, and why?". It computes over the whole declared catalog, on a
typed dependency projection in which ownership and containment create no path and `providesApi`
is reversed: ranked targets, upper-bound blast radius by system and owner, cycles, coupling
points, what-if removal, coverage, and dossiers listing API operations and consumers. TARGET
should link to Catalog Graph for free-form relation browsing and not rebuild its relation,
kind and curve filters.

**Agent skills.** Yes: `https://backstage.io/.well-known/skills/index.json` lists six, among them
`frontend-plugin-development` (dev app, testing, packaging, troubleshooting) and
`backend-plugin-development`. I read parts of the first. `create-app` installed none.

## Answer

The new frontend system with `createFrontendPlugin` and `PageBlueprint`, the existing proxy
backend, and no custom backend plugin work as brief §4.3 describes. Draw the explorer in the
plugin with Cytoscape.js (see `visualization.md`), loaded lazily through the page `loader`.

## Confidence

High for the proxy behaviour and dev setup (run). Medium for full-app installation and navigation
(dev app only). The operator's own Backstage version is unknown (brief §0); older releases had (from memory)
`NavItemBlueprint` and may differ.

## Effect on the design

- **Contradiction:** the repository pins Node 22 (`mise.toml`, `docs/STATUS.md`); Backstage
  1.58.0 needs Node 24.15 or later. Recommendation: pin `node = "24"` before Slice 4.
- The proxy snippet in §4.3 is correct as written. Tests should expect 404 for refused methods.
  Probe `target serve` health directly, since HEAD is refused.
- Keep the guest sign-in module in the plugin's `dev/`; `mise run demo` needs it.
- Any signed-in user (or service principal) can reach the whole graph through the proxy, as the
  ADR of §4.3 should record.
- Cytoscape integration: own the instance in a `useRef`/`useEffect` wrapper, destroy on unmount,
  and take colors from the Backstage theme, since canvas does not inherit CSS.
- Consider vendoring or referencing the Backstage skill for Slice 4 (an operator choice; it is
  third-party content that changes independently of the pinned release).
