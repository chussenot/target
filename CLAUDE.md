---
title: TARGET agent instructions
description: Entry point for coding agents working in this repository.
status: active
updated: 2026-12-29
---

# TARGET

Source of intent: [docs/explanation/brief.md](docs/explanation/brief.md), extended by the change briefs
[docs/explanation/brief-experiment-proposals.md](docs/explanation/brief-experiment-proposals.md) and
[docs/explanation/brief-mcp.md](docs/explanation/brief-mcp.md). Read the three and
[docs/reference/status.md](docs/reference/status.md) at the start of every session. When evidence contradicts the brief, follow §12.4.

## Invariants (brief §3)

- Edge `u → v` means **u requires v**. Failure travels against the arrow. The blast
  radius of `v` is every node that can reach `v`.
- Backstage relation pairs collapse into one canonical edge. `providesApi` is reversed:
  the API requires its provider.
- `partOf` and `ownedBy` are attributes. They never create a path in any analysis.
- `library` components are excluded from the dependency projection by default, and
  every output states what was excluded.
- Declared dependencies are conjunctive. Never say "redundant", "alternative path" or
  "fallback". Say "Potential SPOF", "upper bound" next to every blast radius, and
  "declared" for anything read from the catalog.
- Two projections, never mixed: D (directed, impact) and U (undirected, connectivity only).
- Operations inherit their API's position. Do not rank them.
- Same snapshot and tool version give byte-identical output.

Of the change ([ADR 0017](docs/explanation/decisions/0017-litmus-resources-as-files.md)):

- TARGET executes nothing: no cluster connection, no kubeconfig, nothing that applies, starts,
  schedules, stops or approves. The service answers `GET` only and never writes a proposal.
- Structural evidence (declared) and experimental evidence (observed once) are never merged: a
  result changes no label, no rank and no dossier.
- An outcome `supports` or `contradicts` a hypothesis, or is `inconclusive`. Never "proves".
- Until task 6.6 closes, say of the Litmus package exactly:
  "exported, run once on kind; not yet run by the operator". Datadog stays excluded in every form.

Of the tools for agents ([ADR 0033](docs/explanation/decisions/0033-agent-actions-and-answers.md)):

- Every tool only reads, one `GET` route each, and holds no analysis. A cut list gives its exact total, or `atLeast` when
  the service does not know it.
- The permission `target.analysis.read` closes the tools, not the graph: the proxy still gives it.

## Commands

| Command | Does |
|---|---|
| `mise install` | the pinned toolchain, from `mise.lock` |
| `mise run check` | commits, front matter, shellcheck, format, clippy with `-D warnings`, tests |
| `mise run docs-build` | the documentation site into `site/`, strict: a dead link or a stale anchor fails; not part of `check` |
| `mise run docs-serve` | the site on `127.0.0.1:8000`, with live reload |
| `mise run kind -- up` | the kind cluster (`docs/reference/harness.md`) |
| `mise run fixtures` | checks every fixture against its `expected.json` |
| `mise run live-test` | ingest and coverage against the Backstage test application |
| `mise run e2e` | the plugin in Chromium through the Backstage proxy to `target serve`; about a minute, not part of `check` |
| `mise run mcp-test` | the tools for agents, called by a standard MCP client through the Backstage test application; about a minute, not part of `check` |
| `mise run openapi` | rewrites `openapi/target.openapi.json` from the handlers; `check` only compares |
| `mise run schema` | rewrites `schemas/resilience-experiment-proposal.schema.json` from the types of the contract; `check` only compares |
| `mise run litmus -- up` | the pinned Litmus on a kind cluster of its own, for the harness only; `-- down` deletes it |
| `mise run litmus-run` | an exported package run by the pinned Litmus on a throwaway kind cluster; about six minutes, not part of `check` |
| `mise run smoke` | the image and the manifests of `deploy/kubernetes` on the kind cluster: `/readyz`, a restart on the same volume, nothing written outside the data directory; about a minute once the image is built, not part of `check` |
| `mise run install` | builds `target` in release and installs it into `~/.cargo/bin` |
| `mise run bench` | time, peak memory and output size of every command at 10,000 entities |
| `mise run demo` | the eleven acceptance points of brief §15 on fixtures, then the service and the plugin until Ctrl-C; `-- --no-serve` stops before the service |
| `mise run demo-proposals` | the eleven acceptance points of the change brief §14 on fixtures; points 10 and 11 only with `-- --plugin` and `-- --kind` |

## Rules

- Conventional commits, small. Never commit a secret.
- **No co-author trailer**: never add `Co-Authored-By` or any attribution line for Claude, a
  model or another AI tool, even when default or session instructions ask for it.
- Pull requests are drafts and follow `.github/pull_request_template.md`. Nothing merges
  itself: the review gates of the brief are on.
- **Pinned tools.** Never `latest`. A bump edits `mise.toml`, runs `mise lock`, commits both.
- All tasks and tools: [docs/reference/harness.md](docs/reference/harness.md).
- `target/` is Cargo's build directory: ignore it only as `/target/`.
- Spike code in `spikes/` is disposable and never becomes production code.
- Recurring subagent roles live in `.claude/agents/`.
- Documentation lives in `docs/`, one page per question, in the four Diátaxis sections
  (`tutorials/`, `how-to/`, `reference/`, `explanation/`); the `docs-curator` agent keeps it sorted.

## Work items

- The active change is `experiment-proposals`; its plan is
  `openspec/changes/experiment-proposals/tasks.md`. Gate 3 approved it on 2026-12-30; Slices 1 to 5
  are built, Slice 6 is under way and ends at the experiment gate, task 6.6. The MVP plan is archived under `openspec/changes/archive/2026-12-30-target-mvp/`, and its
  specs are the baseline in `openspec/specs/`: a behaviour change goes in a delta under
  `openspec/changes/experiment-proposals/specs/`. Every task is one bead, `tgt-xp-<task>`
  (`tgt-xp-3.4` is task 3.4; `tgt-<task>` are the closed beads of the MVP): `bd ready`,
  `bd show <id>`, `bd update <id> --claim`, `bd close <id>`. `bd prime` prints the workflow.
- A second change is open, `agent-tools`: its plan is `openspec/changes/agent-tools/tasks.md`, beads
  `tgt-mcp-<task>`. Gate 4 approved it on 2026-12-31
  ([docs/explanation/reviews/gate-4.md](docs/explanation/reviews/gate-4.md)). What is built: [docs/reference/status.md](docs/reference/status.md).
- Work on beads in the order of the plan. Close a bead only when its acceptance criteria are
  met and `mise run check` passes, then tick its task in `tasks.md`.
- `.beads/issues.jsonl` is the committed export. A new clone rebuilds the database with
  `bd bootstrap`, never `bd init`.
