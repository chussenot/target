---
title: Add a fixture
description: Write a small catalog with its expected facts, register it in the tests, let the oracle write its analysis, and record a golden dossier.
audience: contributors
status: active
updated: 2026-12-30
---

# Add a fixture

Every key and rule of the format: [`fixtures/README.md`](../../fixtures/README.md).

First choose which kind you need:

- **A plain fixture** holds entities and the facts that can be read off them. It is two files.
  Do steps 1, 2 and 5.
- **A shape fixture** also holds the expected analysis, and the island of six entities every
  shape carries. Do every step.

The example is a shape named `pair`: `a` requires `b`.

## Steps

1. Write `fixtures/backstage/pair/entities.yaml`. Start from a copy of the nearest fixture, for a shape
   `fixtures/backstage/linear-chain`, and rename its System and Group. Write both sides of every
   relation, sorted by type then target.

2. Write `fixtures/backstage/pair/expected.json` with `fixture` and `catalog` only, **by hand from the
   shape you meant**, not from what a tool prints:

   ```json
   {
     "fixture": "pair",
     "catalog": { "entityCount": 10, "relationCount": 19, "…": "…" }
   }
   ```

   Then check it:

   ```bash
   mise run fixtures
   ```

   A difference is named with both sides:

   ```text
   pair: 19 relations, expected.json says 18
   ```

3. For a shape, define it in spec `graph-analytics`, in the conventions block, and register it
   where the tests hold their own copy of the shapes:

   | File | Add |
   |---|---|
   | `crates/target-cli/tests/fixtures.rs` | a `Shape` in `SHAPES`, and one to the count in `every_shape_fixture_is_present` |
   | `crates/target-cli/tests/fixtures/scenarios.rs` | its number of unmasked nodes in the first test, and a test per scenario you wrote in the spec |
   | `crates/target-core/tests/common/mod.rs` | its name in `SHAPE_FIXTURES`, and one to the length |
   | `scripts/oracle.py` | its name in `SHAPES` |

4. Let the oracle write `analysis`, then **read it against the shape**:

   ```bash
   python3 -I scripts/oracle.py --write
   git status --short fixtures
   ```

   Your fixture and `oracle.py` are the only lines. Another fixture in the list means you changed
   what the oracle computes.

5. Add the fixture to [`fixtures/README.md`](../../fixtures/README.md): its row in the table of
   shapes, or a section of its own, and the number of shape fixtures wherever the page states it.

6. Run `mise run fixtures`, then `mise run check`.

   ```text
   pair: analysis agrees with the oracle
   ```

## Golden dossiers

To hold the dossier of one target of the fixture byte for byte:

1. In `crates/target-cli/tests/dossier.rs`, add the fixture to `FIXTURES` and the target to
   `GOLDEN`, and one to each length.
2. Write the files:

   ```bash
   TARGET_UPDATE_GOLDEN=1 mise x -- cargo test --locked -p target-cli --test dossier golden_files
   ```

3. Read `fixtures/backstage/pair/golden/`, or its diff, as a reader of the dossier would, and commit it.

Do steps 2 and 3 again after any change of the dossier that you meant. The command rewrites
**every** golden file, so the diff shows all that changed.

## What goes wrong

- **`mise run fixtures` passes and the shape is not tested.** A directory missing from `SHAPES`
  is held to the rules of a plain fixture only. Look for its name in the lines of the oracle.
- **``expected.json has no `analysis` ``**: step 4 is not done.
- **`every_shape_fixture_is_present` fails with `left: 12, right: 11`**: the count of step 3.

What holds the expected values, and why the oracle is naive:
[`fixtures/README.md`](../../fixtures/README.md#the-oracle).
