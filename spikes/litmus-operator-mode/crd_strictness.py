"""Report how strict the Litmus CRD schemas are. Disposable spike code.

Usage: python3 -I crd_strictness.py <multi-doc.yaml>...
Needs PyYAML. Reads only; the input is untrusted data and is never executed.
"""
import hashlib
import sys

import yaml


def walk(node, path, out):
    if not isinstance(node, dict):
        return
    t = node.get("type")
    if node.get("x-kubernetes-preserve-unknown-fields"):
        out["preserve"].append(path)
    if t == "object":
        if "properties" not in node and "additionalProperties" not in node \
                and not node.get("x-kubernetes-preserve-unknown-fields"):
            out["open_object"].append(path)
        out["objects"] += 1
        if node.get("required"):
            out["required"].append((path, node["required"]))
    if "enum" in node:
        out["enum"].append((path, node["enum"]))
    if "pattern" in node:
        out["pattern"].append((path, node["pattern"]))
    for key in ("minimum", "maximum", "minLength", "maxLength", "minItems"):
        if key in node:
            out["bounds"].append((path, key, node[key]))
    if t is None and "properties" not in node and "$ref" not in node \
            and not node.get("x-kubernetes-int-or-string") and path:
        out["untyped"].append(path)
    out["nodes"] += 1
    for name, child in (node.get("properties") or {}).items():
        walk(child, f"{path}.{name}", out)
    if isinstance(node.get("items"), dict):
        walk(node["items"], f"{path}[]", out)
    if isinstance(node.get("additionalProperties"), dict):
        walk(node["additionalProperties"], f"{path}{{}}", out)


def main():
    for file in sys.argv[1:]:
        raw = open(file, "rb").read()
        print(f"# {file} sha256={hashlib.sha256(raw).hexdigest()}")
        for doc in yaml.safe_load_all(raw):
            if not doc or doc.get("kind") != "CustomResourceDefinition":
                continue
            spec = doc["spec"]
            print(f"## {doc['metadata']['name']} crd-api={doc['apiVersion']} "
                  f"scope={spec['scope']} "
                  f"preserveUnknownFields={spec.get('preserveUnknownFields')}")
            for v in spec["versions"]:
                out = {k: [] for k in ("preserve", "open_object", "required",
                                       "enum", "pattern", "bounds", "untyped")}
                out["objects"] = out["nodes"] = 0
                schema = (v.get("schema") or {}).get("openAPIV3Schema")
                walk(schema, "", out)
                print(f"- version={v['name']} served={v['served']} "
                      f"storage={v['storage']} "
                      f"subresources={list((v.get('subresources') or {}))} "
                      f"nodes={out['nodes']} objects={out['objects']}")
                for k in ("preserve", "open_object", "untyped"):
                    print(f"  {k} ({len(out[k])}): {out[k][:40]}")
                keep = [r for r in out["required"] if r[0].count(".") <= 3]
                print(f"  required ({len(out['required'])}), shallow: {keep}")
                print(f"  enum ({len(out['enum'])}): {out['enum'][:30]}")
                print(f"  pattern ({len(out['pattern'])}): {out['pattern'][:10]}")
                print(f"  bounds ({len(out['bounds'])}): {out['bounds'][:10]}")


if __name__ == "__main__":
    main()
