# Tasks

Order is the order of work. Each group is a slice of `docs/explanation/brief-mcp.md` §9 Phase 4. Unless a
task names another command, it is verified by `mise run check` passing with the tests it adds. Each task names, in
parentheses, the requirements of `agent-tools` it implements. Gate 4 approved the change on 2026-12-31: task 1.1.

## 1. Slice 1: the plugin and one action

- [x] 1.1 Gate 4, for the operator: decide the points of `docs/explanation/reviews/gate-4.md`, section 1. Then ADRs 0029 to 0033 take their status, ADR 0003 gets its amendment, and what the gate changed is carried into this change; verify the packet names each decision with its date, and `mise run docs-build` and `mise run openspec-check` pass
- [x] 1.2 Create `plugins/backstage-plugin-target-backend` with its configuration schema, the generated types and the client with its timeout and its table of errors ("Errors that say what to do"); verify the scenarios with a stub of the service, that the schema marks the token secret, and that `check` fails when the generated types differ from the OpenAPI document
- [x] 1.3 Implement the one function that registers an action, with the permission, the log and the strict parameters, and register `get-snapshot` ("Credentials required", "Read permission of a user", "Strict parameters", "Each call is logged"); verify the scenarios with the test backend of Backstage, a denied user included, and that the service receives no request when a call is refused
- [x] 1.4 Serve it from the test application: the MCP Actions backend, the focused server `target`, a restricted static token, and `mise run mcp-test` with a standard client ("Static token restricted to the plugins it needs", "Snapshot named and pinned"); verify the scenarios, that `mise run e2e` still passes, and that Claude Code connected once: the name it gives the tool and the size it counts are written in the study, and the budget is confirmed, or set to 15,000 characters if both copies of an answer are counted, with the sizes of ADR 0033 measured again and what no longer fits raised to the operator

## 2. Slice 2: reading the analysis

- [x] 2.1 Add `limit` to `graph/neighborhood`, 1 to 500, default 500 (`http-api`: "Neighborhood cap and truncation marker", approved at Gate 4); verify its scenarios, that an answer without `limit` keeps the bytes it had, that `mise run openapi` leaves no difference, and that the generated types are regenerated in every plugin that holds them
- [x] 2.2 Implement the reduction of ADR 0033: dropped fields, the cut of whole lists, the halving, the record of what was cut and the withheld answer ("Budget of an answer", "Nothing cut silently"); verify the scenarios, a test that every value kept is at its place in the source, and one that no total is the length of a list the service cut
- [x] 2.3 Register `get-coverage` and `list-targets` ("Descriptions carry the reading rules", "Nothing cut silently", "Catalog text stays data"); verify the scenarios and that a page and its cursor give every target once on `star`
- [x] 2.4 Register `get-dossier` ("Descriptions carry the reading rules", "Budget of an answer"); verify on the largest hubs of `real-catalog`
- [x] 2.5 Register `get-neighbourhood` and `find-path` ("One tool reads one route", "Strict parameters"); verify the scenarios on `bridge` and `linear-chain`

## 3. Slice 3: what-if and proposals

- [x] 3.1 Register `simulate-removal` ("Errors that say what to do", "Descriptions carry the reading rules"); verify a busy service gives the delay and one request, and a removal on `shared-database` equals its route
- [x] 3.2 Register `list-proposals`, `get-proposal` and `list-results` ("One tool reads one route", "Snapshot named and pinned"); verify with the stored proposal `complete` served alone, one over the budget, a draft, a refusal and a service without a proposals directory

## 4. Slice 4: verification

- [x] 4.1 Extend `mise run mcp-test` to parity on fixtures, the budget on `real-catalog`, the token cases, the workflow, and a denied user on each of the ten, by a unit test over every registered action ("Ten read-only tools", "Credentials required", "Read permission of a user", "One tool reads one route", "Budget of an answer", "Whole graph for every allowed caller", "Questions answered by a workflow"); verify the scenarios of the seven
- [ ] 4.2 Write the reference page of the tools, and generate it from the registered schemas if that is cheap; verify each parameter and error of the page against the registered actions, and `mise run docs-build`
- [ ] 4.3 Write the how-to that installs, configures and connects an agent, and update the security model, the page of the plugin, README, `CLAUDE.md`, status and the glossary ("Read permission of a user", "Static token restricted to the plugins it needs", "Whole graph for every allowed caller"); verify the client configuration shown was run against the test application, and the page says what a static token grants, that the permission closes the tools and not the proxy, asks to read `backend.auth.externalAccess` before installing, shows how an instance leaves the three proposal actions out, and says where refused calls are recorded
- [ ] 4.4 Independent review of the change against `docs/explanation/brief-mcp.md` §11, reading every action for analysis in TypeScript; verify each finding is resolved or recorded in `docs/explanation/reviews`
