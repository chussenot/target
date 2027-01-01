"""Disposable: the entities of a YAML file, one JSON object a line, for service.py."""
import json, sys, yaml
with open(sys.argv[2], "w") as f:
    for e in yaml.load_all(open(sys.argv[1]), Loader=yaml.CSafeLoader):
        if e: f.write(json.dumps(e, separators=(",", ":")) + "\n")
