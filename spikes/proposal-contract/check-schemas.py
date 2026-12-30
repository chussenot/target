"""Question 11: do the generated schemas say what serde enforces?

For every instance written by schema-gen, compares three verdicts: serde's (the types, with
deny_unknown_fields), and an independent validator's (python-jsonschema, draft 2020-12) on
the schema of each generator. Run with python3 -I.

    check-schemas.py <out-dir-of-schema-gen>
"""
import json
import sys
from importlib.metadata import version
from pathlib import Path

from jsonschema import Draft202012Validator

out = Path(sys.argv[1])
instances = json.loads((out / "instances.json").read_text(encoding="utf-8"))
validators = {}
for generator in ("schemars", "utoipa"):
    schema = json.loads((out / f"proposal.{generator}.schema.json").read_text(encoding="utf-8"))
    Draft202012Validator.check_schema(schema)
    validators[generator] = Draft202012Validator(schema)

print(f"python-jsonschema {version('jsonschema')}, draft 2020-12; both schemas are valid schemas")
print("| Instance | serde | schemars | utoipa |")
print("|---|---|---|---|")
word = {True: "accepts", False: "refuses"}
disagreements = {generator: 0 for generator in validators}
for instance in instances:
    serde = instance["serdeAccepts"]
    cells = []
    for generator, validator in validators.items():
        verdict = validator.is_valid(instance["document"])
        disagreements[generator] += verdict != serde
        cells.append(word[verdict] + ("" if verdict == serde else " **(differs)**"))
    print(f"| {instance['name']} | {word[serde]} | {cells[0]} | {cells[1]} |")
print("disagreements with serde:", disagreements, "of", len(instances))
