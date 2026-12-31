---
title: Read a dossier
description: Produce the dossier of one target as Markdown, walk its sections in order, then take one answer out of its JSON form.
audience: users
status: active
updated: 2026-12-30
---

# Read a dossier

At the end of this lesson you will have the dossier of the shared database in a file you can
send to its team, and you will know what each of its sections tells you.

It takes about ten minutes.

## Before you start

Do [Your first analysis](01-your-first-analysis.md) first. In a terminal at the root of the
repository, set the path and the data directory as you did there, and ingest the fixture:

```sh
export PATH="$(cargo metadata --format-version 1 | jq -r .target_directory)/release:$PATH"
export TARGET_DATA_DIR="$HOME/target-tutorial"
target ingest --from-file fixtures/backstage/shared-database
```

```text
[...]
snapshot 4745972665a3131640f6d21b89d1723e8aa4d671682f1c12206ae5d4b1c03ec7
status: already stored, file left untouched, last-seen time updated
[...]
```

## 1. Produce the dossier

```sh
target dossier resource:default/db --format md > "$HOME/db-dossier.md"
grep '^## ' "$HOME/db-dossier.md"
```

The file has ten sections. Every dossier has the same ten, in this order:

```text
## Target
## Snapshot
## Analysis configuration
## Why
## Impact, upper bound over declared dependencies
## Exposure
## Surfaces to probe
## Investigation questions
## Unknowns
## Confidence
```

Open the file in your editor and keep it beside this page. In the terminal, this small function
prints one section at a time:

```sh
section() { awk -v title="## $1" '/^## / { show = (index($0, title) == 1) } show' "$HOME/db-dossier.md"; }
section Target
```

```text
## Target

- **Entity:** `resource:default/db`
- **Kind:** Resource
- **Declared type:** `database`
- **Declared owner:** `group:default/team-data`
- **Declared system:** `system:default/data`
- **Domain declared by the system:** `domain:default/retail`
- **Declared lifecycle:** not declared
[...]
```

**Target** says what the entity is and who owns it: a database of `team-data`.

## 2. See what it was computed from

```sh
section Snapshot
section "Analysis configuration"
```

```text
## Snapshot

- **Snapshot:** `4745972665a3131640f6d21b89d1723e8aa4d671682f1c12206ae5d4b1c03ec7`
- **First ingested:** `2026-12-30T08:03:46.247Z`
- **Catalog read:** `file`
[...]
## Analysis configuration

- **Tool version:** 0.3.1
- **Excluded component types:** `library` (1 excluded)
- **Nodes of an excluded type:** 1 (crossed by dependency chains, never a target, in no count)
- **Label thresholds:** top percent (p) 5, fan-in floor 5, fan-out floor 5, transit floor 5, Potential SPOF floor 5, separated floor (s) 5
[...]
```

**Snapshot** and **Analysis configuration** name the catalog content and the settings behind
every number below. Your ingestion time differs; the snapshot id does not. When a colleague sends
you a dossier, compare these two sections first: same id, tool version and configuration, same
analysis.

## 3. Read why it stands out

```sh
section Why
```

```text
## Why

2 labels. Each label is one rule on the declared graph, with its evidence; there is no combined score.

### Potential SPOF

The blast radius, an upper bound over declared dependencies, counts at least the Potential SPOF floor, and the transitive dependents span at least 2 declared systems or at least 2 declared owners.

- **Value:** blast radius 5, upper bound over declared dependencies, at least the Potential SPOF floor of 5
- **Transitive dependents (upper bound over declared dependencies):** 5: `component:default/o1`, `component:default/o2`, `component:default/p1`, `component:default/s1`, `component:default/w`
- **Declared systems among them:** 4: `system:default/orders`, `system:default/payments`, `system:default/shipping`, `system:default/storefront`
- **Declared owners among them:** 4: `group:default/team-orders`, `group:default/team-payments`, `group:default/team-shipping`, `group:default/team-web`
[...]
```

**Why** gives each label with its rule, then the evidence: the five entities, the four systems
and the four owners that made `db` a Potential SPOF. There is no score to interpret.

## 4. Read what could be affected

```sh
section Impact
```

```text
[...]
| Impact | Count (upper bound over declared dependencies) | Declared entities |
| --- | ---: | --- |
| Direct dependents | 4 | `component:default/o1`, `component:default/o2`, `component:default/p1`, `component:default/s1` |
| Dependents reached through an excluded type | 0 | none |
| Transitive dependents (blast radius) | 5 | `component:default/o1`, `component:default/o2`, `component:default/p1`, `component:default/s1`, `component:default/w` |
| Declared systems of the transitive dependents | 4 | `system:default/orders`, `system:default/payments`, `system:default/shipping`, `system:default/storefront` |
| Declared domains of the transitive dependents | 1 | `domain:default/retail` |
| Declared owners of the transitive dependents | 4 | `group:default/team-orders`, `group:default/team-payments`, `group:default/team-shipping`, `group:default/team-web` |
[...]
```

**Impact** looks at what requires `db`. Four components require it directly; the fifth, `w`,
requires those four. Every count is an upper bound over declared dependencies.

## 5. Read what it requires

```sh
section Exposure
```

```text
[...]
| Exposure | Count | Declared entities |
| --- | ---: | --- |
| Direct dependencies | 0 | none |
| Dependencies reached through an excluded type | 0 | none |
| Transitive dependencies | 0 | none |
| Shared resources among them | 0 | none |
```

**Exposure** looks the other way, at what `db` itself requires. It declares nothing, so every
line is 0.

## 6. Find where to look

```sh
section "Surfaces to probe"
```

```text
[...]
| Requires it directly | Declared system | Declared owner |
| --- | --- | --- |
| `component:default/o1` | `system:default/orders` | `group:default/team-orders` |
| `component:default/o2` | `system:default/orders` | `group:default/team-orders` |
| `component:default/p1` | `system:default/payments` | `group:default/team-payments` |
| `component:default/s1` | `system:default/shipping` | `group:default/team-shipping` |
[...]
```

**Surfaces to probe** lists the places where the target meets the others. For a database, they
are the components that call it, each with the team to talk to.

## 7. Take the questions to the teams

```sh
section "Investigation questions"
```

```text
## Investigation questions

Fixed templates, filled with ids and counts of the sections above.

- `resource:default/db` is required by components of 3 teams across 3 systems. What happens to each when it is slow rather than down?
- `resource:default/db` has 4 declared direct dependents: `component:default/o1`, `component:default/o2`, `component:default/p1` and `component:default/s1`. Which of them fail open, serve cached data or treat `resource:default/db` as optional?
```

**Investigation questions** is the part to bring to a review. The catalog cannot answer these;
the owners named above can.

## 8. Know what the dossier cannot tell

```sh
section Unknowns
section Confidence
```

```text
## Unknowns

What the catalog cannot tell about this target.

- Runtime redundancy of the target: the catalog cannot show whether it is replicated in production.
- Whether each declared dependency is hard or soft: the catalog declares that a dependency exists, not what happens without it. Every declared dependency is read as required.
[...]
- **Catalog completeness:** high (0 of 4 checks failed)
[...]
| Check | Result | Input |
| --- | --- | --- |
| Owner declared | passed | `group:default/team-data` |
| System declared | passed | `system:default/data` |
| Every definition of its own or provided APIs parsed | passed | no API definition to parse |
| Direct neighbours that declare a dependency edge themselves | passed | 4 of 4 (at least a share of 0.5): `component:default/o1`, `component:default/o2`, `component:default/p1`, `component:default/s1` |
```

**Unknowns** lists what no catalog declares. `db` may well be replicated: this dossier cannot
see it. **Confidence** tells how complete the catalog is around `db`, from four checks. All four
passed; it is not a probability of failure.

## 9. Read the same dossier as JSON

A program reads the JSON form, which has the same sections:

```sh
target dossier resource:default/db --format json | jq -c 'keys_unsorted'
```

```json
["target","snapshot","analysis","why","impact","exposure","surfaces","questions","unknowns","confidence"]
```

Take the direct dependents and the confidence out of it:

```sh
target dossier resource:default/db --format json | jq '{direct: .impact.direct, confidence: .confidence.level}'
```

```json
{
  "direct": {
    "count": 4,
    "ids": [
      "component:default/o1",
      "component:default/o2",
      "component:default/p1",
      "component:default/s1"
    ]
  },
  "confidence": "high"
}
```

The same four components as in step 4.

## What you have

- `$HOME/db-dossier.md`, a document you can send to a team;
- the order of a dossier: what it is, why it stands out, what could be affected, where to look,
  what to ask, what is unknown.

## Where to go next

- The next lesson, [Ask a what-if and compare two snapshots](03-what-if-and-diff.md).
- [Write the dossier of a target](../how-to/write-a-dossier.md): the same task on your own catalog,
  with links to your Backstage.
- [`target dossier`](../reference/cli.md#target-dossier): its options.
- [How to read what TARGET says](../explanation/reading-the-output.md): what the words promise and
  what they do not.
