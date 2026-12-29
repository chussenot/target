---
title: Development harness
description: The pinned tools, the mise tasks, the CI workflows, the cloud session hook, the kind cluster and the Backstage test application.
status: active
updated: 2026-12-29
---

# Development harness

Adapted from the harness of [a2p](https://github.com/chussenot/a2p), same owner. What was
taken, adapted and left is listed at the end.

## Tools

`mise install` installs everything from `mise.lock`; `mise run check` is the whole local CI.

| Tool | Version | For |
|---|---|---|
| Rust | 1.100.1 (`rust-toolchain.toml`, through rustup) | the product |
| Node | 26.15.1 | OpenSpec, `backstage/`, `plugins/` |
| Yarn | 4.19.0 | the workspace of `backstage/` and `plugins/` |
| OpenSpec | 2.5.0 | specifications (Stage C) |
| Beads (`bd`) | 1.4.2 | work queue (Stage D) |
| cargo-deny | 0.22.3 | advisories, licences, banned crates and sources (`deny.toml`) |
| Cocogitto | 7.0.0 | commit gate, releases |
| shellcheck | 0.12.0 | `lint-scripts` |
| kind, kubectl | 0.33.0, 1.37.4 | deployment smoke test |
| jq | 1.8.2 | scripts |

Pinned, never `latest`. `[settings] locked = true` makes mise install from `mise.lock` and
nothing else: each download is a recorded URL with its checksum.

### Bump a pinned tool

Edit the pin in `mise.toml`, run `MISE_LOCKED=0 mise lock`, commit both files. The mise version is
written in `mise.toml`, the session hook and the workflows; `scripts/pins_test.sh` fails
when they disagree. `mise run outdated` lists what has a newer release.

## Tasks

| Task | Does | In CI |
|---|---|---|
| `check` | every gate below, serially | |
| `commits-check` | every commit since `main` is a conventional commit | `ci` (pull requests) |
| `check-docs` | every Markdown file has front matter with `title` and `description` | `ci` |
| `lint-scripts` | shellcheck on `scripts/` and `.claude/hooks/`, then `pins_test.sh` | `ci` |
| `rust` | `cargo fmt --check`, clippy with `-D warnings`, tests; a no-op until the workspace exists | `ci` |
| `backstage` | the Yarn workspace: install from `yarn.lock`, then `plugin`, then types, lint and build of `backstage/`, which installs the plugin | `ci` |
| `plugin` | `plugins/backstage-plugin-target`: its generated types equal what `openapi/target.openapi.json` gives, then types, lint and component tests; needs the install of `backstage` | `ci`, through `backstage` |
| `plugin-types` | writes the plugin's types from `openapi/target.openapi.json`; `plugin` only compares; not part of `check` | |
| `backstage-start` | serve the test Backstage on `127.0.0.1:7007` | |
| `live-test` | `scripts/live_test.sh`: `target ingest` and `target coverage` against the test Backstage, which it starts and stops; not part of `check` | `ci`, in the `backstage` job |
| `kind -- up \| load IMAGE... \| down` | the kind cluster | |
| `outdated` | pinned tools with a newer release | `tools` (weekly) |
| `fixtures` | every directory of `fixtures/` against its `expected.json` and the rules of `fixtures/README.md` (the same test runs in `rust`), then the analysis expectations against their test oracle, `fixtures/tools/oracle.py`, which needs the `python3` of the machine | `ci`, through `rust`, for the test; nothing runs the oracle |
| `openapi` | writes `openapi/target.openapi.json`, the committed copy of the OpenAPI document, from the handlers of `target serve`; `rust` only compares the two and fails when they differ (`crates/target-cli/tests/serve_openapi.rs`); not part of `check` | |
| `bench` | builds in release, generates `generated-large` (10,000 entities, 40,000 declared relations; `fixtures/README.md`) and prints the wall time, the peak memory and the output size of `ingest`, `coverage`, `targets` on one thread and on all, one `dossier`, one `whatif` with and without betweenness, and `diff`, one line per measure (`crates/target-cli/examples/bench.rs`); not part of `check` | |
| `demo` | arrives with Slice 5 | |

`CARGO_TARGET_DIR` points outside the repository (`~/.cache/target-tool/cargo`) when
commands run through mise: worktrees share one build directory, and no `target/` directory
appears in the tree.

## Workflows

| Workflow | Runs |
|---|---|
| `ci.yml` | `check-docs`, `lint-scripts`, `rust`, `backstage` (the plugin's gates and the build of the test application) then `live-test`; on pull requests, `cog check` on every commit |
| `tools.yml` | weekly: keeps one issue open listing outdated pins |
| `dependabot.yml` | weekly pull requests for the pinned action SHAs |

Actions are pinned by commit SHA. There is no automatic merge: the review gates of the brief
(§12.2) are on.

## Commits and pull requests

- Conventional commits. `cog check` rejects a pull request with a commit it cannot parse.
- **No `Co-Authored-By` trailer** and no other attribution line for an AI tool.
  `.claude/settings.json` sets the attribution to empty.
- Pull requests follow `.github/pull_request_template.md`: Why, What, Decisions taken,
  Checked, Not checked.

## Cloud sessions

`.claude/hooks/session-start.sh` runs at the start of a Claude Code cloud session and only
there. It installs the pinned mise (checked against its sha256) and the pinned tools,
bootstraps the beads database once the repository has one, probes the hosts the work needs,
and starts the Docker daemon. With `TARGET_KIND=up` in the environment's variables it also
starts the kind cluster.

## Containers and the kind cluster

```bash
scripts/kind.sh up                 # cluster `target`, context kind-target, about 40 s
scripts/kind.sh load IMAGE...      # pull on the host, copy into the node
scripts/kind.sh down
```

- `scripts/kind.yaml` has two settings without which no cluster starts on a cloud machine
  (cgroup v1, and `oom_score_adj`).
- A node has no outbound network in a cloud session, so a pod cannot pull: `load` the image
  first, and give it a version tag or `imagePullPolicy: IfNotPresent`.
- Do not use `kind load docker-image`: it fails with Docker's containerd image store.
- Give containers `--memory`. The machine has 4 cores and 16 GB without swap.
- `KIND_CLUSTER=name` selects another cluster.

The cluster is for the deployment smoke test of Slice 5. Nothing else needs it.

## Backstage test application

`backstage/` is a Backstage 1.58.0 app for developing TARGET. It is not a Backstage to
deploy. It installs the plugin of `plugins/backstage-plugin-target`: `packages/app` names it
in its dependencies and `app.packages: all` finds it there.

The repository root is the Yarn workspace: `package.json`, `yarn.lock` and `.yarnrc.yml` are
there, with `backstage/` and `plugins/*` as its members, so that one install serves both and
the application and the plugin resolve one copy of React and of every Backstage package. The
plugin could not be a member of a workspace rooted in `backstage/`: it is outside that
directory. `backstage/` stays the root the Backstage CLI works from for the application (its
`app-config.yaml`, `backstage.json` and `tsconfig.json`).

```bash
TARGET_CATALOG_TOKEN=local-dev-token mise run backstage-start
```

- Backend plugins: app, auth with the guest provider, catalog, proxy. SQLite in memory.
- `backstage/catalog/` is a 15-entity example catalog: two systems in one domain, a
  `library` component, a database shared by both systems, one dangling `dependsOn`, one API
  with two providers.
- The static token is restricted to `catalog.entity.read`, as
  [ADR 0004](adr/0004-catalog-access.md) requires. The backend refuses to start without it.
- The proxy endpoint `/target` is configured as in brief §4.3, towards `TARGET_URL`
  (default `http://127.0.0.1:8080`). The token it adds is `TARGET_API_TOKEN` of the
  backend's environment: it is in no file, and the browser never receives it.

### The plugin in a browser

`target serve` on a fixture, behind the proxy of the test application:

```bash
export TARGET_API_TOKEN=local-api-token          # the same value for both processes
export TARGET_DATA_DIR="$(mktemp -d)"
target ingest --from-file fixtures/shared-database
target serve --listen 127.0.0.1:8080 &
TARGET_CATALOG_TOKEN=local-dev-token mise run backstage-start
```

Then `http://127.0.0.1:7007/target`, entering as a guest. The backend serves the application
as it was built when the backend started: after a change of the plugin, `mise run backstage`
and start it again. `scripts/record_plugin_responses.sh` records the answers the component
tests of the plugin replay.

### Live test

```bash
mise run backstage    # once: the dependencies and the build of backstage/
mise run live-test    # about 30 s after that
```

`scripts/live_test.sh` is the only test that runs `target` against a real catalog backend;
every other test uses a mock catalog or files. It is not part of `mise run check`: it needs
the Node dependencies installed and `backstage/` built, and port 7007 free. In CI it is
a step of the `backstage` job, after the build.

It builds the `target` binary, starts the backend with `yarn start` and a token generated
for the run, waits until the catalog holds every entity of `backstage/catalog/` and has
stopped changing, and prints one line per check:

| Check | Proves |
|---|---|
| Two ingests print one snapshot id; the second says `already stored` | Idempotent ingestion against a live backend (risk R24) |
| The backend is restarted, the entities get new uids, a third ingest prints the same id; the data directory holds one snapshot | `uid`, `etag` and the other volatile fields are outside the id |
| `target coverage --format json` against the catalog files: entities by kind, the three `Location` entities counted and not ingested, `money-lib` excluded as a `library`, the dangling `dependsOn` to `legacy-mailer`, `payments-api` with two declared providers | The coverage report states what the catalog declares. The expected values are computed from `backstage/catalog/*.yaml` and `app-config.yaml` by `scripts/live_test_expected.js`, not copied from a run |
| Without `TARGET_CATALOG_TOKEN`, and with a token the backend refuses (`401`): exit status 1, the cause on standard error, no snapshot | Authentication failures against the real API |
| The token occurs in no output of any run and in no file of the data directories | The token is neither logged nor stored |

The backend it started is stopped on every exit, and its files are in a temporary directory
removed at the end; `LIVE_TEST_KEEP=1` keeps it, with the backend's log and the output of
every `target` run. `LIVE_TEST_START_TIMEOUT` (seconds, default 240) bounds one start of the
backend. The test refuses to run when something already listens on `127.0.0.1:7007`.

It does not cover: a PostgreSQL-backed catalog, a catalog that changes during the ingest,
rate limiting, pagination over more than one page (the example catalog has 18 entities).
The mock-catalog tests of `crates/target-cli/tests/` cover the last three.

## From a2p: taken, adapted, left

| | Items |
|---|---|
| Taken | locked mise pins, `scripts/kind.sh`, `scripts/kind.yaml`, pull request template, Cocogitto hooks and changelog template, `commits-check`, `pins_test.sh`, `outdated.sh` with `tools.yml`, Dependabot for actions |
| Adapted | session hook (no pact, recount or Ponytail), `ci.yml` (Rust gates), `check-docs.sh` (front matter keys only), shared build directory (Cargo instead of Go), Backstage test application (no a2p plugin; proxy and example catalog added) |
| Left | `scripts/platform.sh` and `platform/` (Argo CD, Crossplane, GitLab, runner, Terraform, database), automatic merge, "decide, do not ask", the Diátaxis and MkDocs rules, the resource sampler and `trim.sh` |
| Later | pact and recount if Stage E runs several agents |

## Plan and work items

- `openspec/changes/target-mvp/` holds the proposal, the design, one spec per capability and
  `tasks.md`. `mise run openspec-check` validates it strictly and is part of `mise run check`.
- `.beads/` holds the work queue: one epic per slice, one bead per task, numbered like the
  plan (`tgt-2.5` is task 2.5). `scripts/beads-from-tasks.py <change>` built them, with the
  blockers listed in that script. `.beads/issues.jsonl` is the committed export; the database
  itself is not committed, and the session hook rebuilds it with `bd bootstrap`.
- `bd init` also writes instruction files for other coding tools (`AGENTS.md`, `.codex/`,
  `.cursor/`, `.agents/`). They were removed: this repository keeps one instruction file,
  `CLAUDE.md`.
- Git hooks come from `.beads/hooks/` (`core.hooksPath`); they keep the export in step with commits.
