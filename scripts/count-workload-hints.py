#!/usr/bin/env python3
"""Count, on one snapshot, the labelled targets that declare Kubernetes workload hints.

A RESEARCH SCRIPT (change brief "experiment proposals", §12 Phase 1). Never shipped, never
imported by the tool, and not a subcommand: it answers one question before anything is
designed on it. Do the catalog's entities declare, in practice, the annotations a `declared`
workload selector would be read from (brief §4.3)?

    python3 -I scripts/count-workload-hints.py [options] [-- options of `target targets`]

    --data-dir DIR           the data directory; TARGET_DATA_DIR, else `data`
    --snapshot ID|latest|PATH
                             the snapshot: a full id, `latest` (the default) or the path of
                             a snapshot file
    --targets-json FILE      a document `target targets --format json` printed for that
                             snapshot, instead of running `target`
    --target-bin PATH        the `target` binary to run; `target` on the path by default
    --format json|table      JSON (the default) or aligned text
    --show-annotation-keys   also print the other annotation KEYS that contain `kubernetes`,
                             `k8s` or `argo`, with how many entities carry each. A key can
                             name your organisation or a product of it: read the list before
                             you share it. Without this flag only their number is printed.
                             No annotation VALUE is printed, with or without the flag.

What follows `--` goes to `target targets` unchanged, for the analysis configuration the
labels were read under (`-- --potential-spof-floor 20 --top-percent 2`). A filter there is
refused: the counts are of the whole snapshot.

It reads two things: `raw` of the snapshot file, for `metadata.annotations` of each entity
(brief §5.7), and the labels of each target, which it does not recompute: it runs
`target targets --format json` on the same snapshot. It writes nothing, anywhere but on
standard output.

The output holds counts only: no entity name, no ref, no annotation value, no owner, no
type name, and of the snapshot id its first 12 characters. A hint is declared when the
annotation is a string that is not blank.

The label selectors are also counted by shape, because the Litmus export of the design takes
one `key=value` requirement and refuses the rest (ADR 0023, risk R37): exactly one
`key=value`; several requirements; any other single requirement (set-based, `!=`, `==`, a
key alone, or a text that is no selector); and an annotation that is present and blank. The
shape is read from the text; no value is printed.

Exit status: 0 the counts were printed; 1 it failed, one line on standard error says why;
2 the command line could not be read.
"""

import argparse
import json
import os
import shutil
import subprocess
import sys
from collections import Counter
from pathlib import Path

# The label ids of docs/reference/labels.md, in the order `target targets` counts them.
LABELS = (
    "cluster-coupling",
    "cycle-member",
    "fan-in-hub",
    "fan-out-hub",
    "potential-spof",
    "shared-api",
    "shared-resource",
    "transit-point",
)
# Brief §4.4: a component carrying one of these gets a redundancy draft.
REQUIRED_LABELS = ("potential-spof", "fan-in-hub", "transit-point")
KINDS = ("component", "api", "resource")

# Output name -> annotation key. The first three are the hints of brief §4.3.
HINT_KEYS = {
    "kubernetesId": "backstage.io/kubernetes-id",
    "kubernetesNamespace": "backstage.io/kubernetes-namespace",
    "kubernetesLabelSelector": "backstage.io/kubernetes-label-selector",
    "kubernetesCluster": "backstage.io/kubernetes-cluster",
}
# The shapes of a `backstage.io/kubernetes-label-selector` value, in the order they are printed.
SELECTOR_SHAPES = ("oneEquality", "severalRequirements", "setBasedOrOther", "empty")
# What another annotation key must contain, in lower case, to be counted as a custom hint.
KEY_PATTERNS = ("kubernetes", "k8s", "argo")

DEFAULT_EXCLUDED_TYPES = ["library"]
# Options of `target targets` that select rows or belong to this script.
REFUSED_PASS_THROUGH = (
    "--kind",
    "--system",
    "--domain",
    "--owner",
    "--label",
    "--platform",
    "--format",
    "--snapshot",
    "--data-dir",
    "--list-limit",
)


class Failure(Exception):
    """Something the operator can act on: printed in one line, exit status 1."""


def read_json(path, what):
    try:
        with open(path, encoding="utf-8") as file:
            return json.load(file)
    except OSError as error:
        raise Failure(f"cannot read {what} {path}: {error.strerror}") from None
    except ValueError as error:
        raise Failure(f"{what} {path} is not JSON: {error}") from None


def snapshot_path(data_dir, snapshot):
    """The snapshot file `--snapshot` names, the way `target` resolves it."""
    if snapshot != "latest" and Path(snapshot).is_file():
        return Path(snapshot)
    if snapshot == "latest":
        pointer = data_dir / "latest"
        try:
            snapshot = pointer.read_text(encoding="utf-8").strip()
        except OSError as error:
            raise Failure(
                f"cannot read {pointer}: {error.strerror}; is {data_dir} a data directory with an ingested snapshot? (--data-dir, TARGET_DATA_DIR)"
            ) from None
    if len(snapshot) != 64 or any(c not in "0123456789abcdef" for c in snapshot):
        raise Failure("--snapshot takes a full id of 64 hexadecimal digits, `latest`, or the path of a snapshot file")
    path = data_dir / "snapshots" / f"{snapshot}.json"
    if not path.is_file():
        raise Failure(f"no snapshot file {path}")
    return path


def run_targets(binary, path, pass_through):
    """The document of `target targets --format json` on that snapshot file."""
    found = shutil.which(binary)
    if found is None:
        raise Failure(
            f"`{binary}` is not on the path: build it with `mise run install` (docs/how-to/install-and-build.md), "
            "or name it with --target-bin, or give its output with --targets-json"
        )
    command = [found, "targets", "--snapshot", str(path), "--format", "json", *pass_through]
    try:
        done = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
    except OSError as error:
        raise Failure(f"cannot run {found}: {error.strerror}") from None
    if done.returncode != 0:
        said = done.stderr.decode("utf-8", "replace").strip().splitlines()
        raise Failure(f"`target targets` exited with status {done.returncode}: {said[0] if said else 'no message'}")
    try:
        return json.loads(done.stdout)
    except ValueError as error:
        raise Failure(f"`target targets --format json` did not print JSON: {error}") from None


def annotations_of(raw, ref):
    """`metadata.annotations` of one entity of `raw`, or nothing."""
    entity = raw.get(ref)
    metadata = entity.get("metadata") if isinstance(entity, dict) else None
    found = metadata.get("annotations") if isinstance(metadata, dict) else None
    return found if isinstance(found, dict) else {}


def declared(annotations):
    """The names of HINT_KEYS this entity declares."""
    return {name for name, key in HINT_KEYS.items() if isinstance(annotations.get(key), str) and annotations[key].strip()}


def hints(raw, refs):
    """The counts of one population of entities. `refs` may repeat a ref: it is counted each time."""
    refs = list(refs)
    counts = Counter()
    for ref in refs:
        has = declared(annotations_of(raw, ref))
        counts.update(has)
        selector = "kubernetesId" in has or "kubernetesLabelSelector" in has
        counts["anyHint"] += bool(has - {"kubernetesCluster"})
        counts["idOrSelector"] += selector
        counts["idOrSelectorAndNamespace"] += selector and "kubernetesNamespace" in has
    return {
        "entities": len(refs),
        **{name: counts[name] for name in HINT_KEYS},
        "anyHint": counts["anyHint"],
        "idOrSelector": counts["idOrSelector"],
        "idOrSelectorAndNamespace": counts["idOrSelectorAndNamespace"],
    }


def selector_shape(text):
    """The shape of one label-selector annotation: a name of SELECTOR_SHAPES.

    `oneEquality` is what the Litmus export of the design takes: one `key=value`, with a key
    and a value that are not empty and a single `=`. A comma outside parentheses separates
    requirements. Everything else that is not blank is `setBasedOrOther`.
    """
    text = text.strip()
    if not text:
        return "empty"
    depth = 0
    for character in text:
        if character == "(":
            depth += 1
        elif character == ")":
            depth = max(0, depth - 1)
        elif character == "," and depth == 0:
            return "severalRequirements"
    key, equals, value = text.partition("=")
    plain = equals and key and value and not any(c in key + value for c in "=!() \t")
    return "oneEquality" if plain else "setBasedOrOther"


def selector_shapes(raw, refs):
    """How many entities of `refs` carry a label-selector annotation of each shape."""
    counts = Counter()
    for ref in refs:
        value = annotations_of(raw, ref).get(HINT_KEYS["kubernetesLabelSelector"])
        if isinstance(value, str):
            counts[selector_shape(value)] += 1
    return {"entities": len(refs), **{shape: counts[shape] for shape in SELECTOR_SHAPES}}


def other_keys(raw, refs, show):
    """The custom annotation keys that look like workload hints, over the entities `refs`."""
    entities, components, carrying = Counter(), Counter(), 0
    for ref in refs:
        keys = {
            key
            for key in annotations_of(raw, ref)
            if isinstance(key, str) and key not in HINT_KEYS.values() and any(p in key.lower() for p in KEY_PATTERNS)
        }
        carrying += bool(keys)
        entities.update(keys)
        if ref.startswith("component:"):
            components.update(keys)
    out = {
        "matching": list(KEY_PATTERNS),
        "distinctKeys": len(entities),
        "entitiesWithOne": carrying,
        "byPattern": {p: sum(1 for key in entities if p in key.lower()) for p in KEY_PATTERNS},
        "keysShown": show,
    }
    if show:
        out["keys"] = [
            {"key": key, "entities": entities[key], "components": components[key]}
            for key in sorted(entities, key=lambda key: (-entities[key], key))
        ]
    return out


def count(snapshot, document, show_keys):
    """The whole output document, from a snapshot file and the `targets` document about it."""
    for member in ("id", "content", "raw"):
        if member not in snapshot:
            raise Failure(f"the snapshot file has no `{member}`: not a snapshot (docs/reference/snapshot-store.md)")
    raw, content = snapshot["raw"], snapshot["content"]
    try:
        data, analysis = document["data"], document["analysis"]
        told = document["snapshot"]["id"]
        rows = data["targets"]
        label_counts = {entry["id"]: entry for entry in data["labelCounts"]}
        filtered = data["matched"] != data["total"] or len(rows) != data["total"]
    except (KeyError, TypeError):
        raise Failure("the targets document is not what `target targets --format json` prints (docs/reference/output-documents.md)") from None
    if told != snapshot["id"]:
        raise Failure(f"the targets document is about snapshot {told[:12]} and the snapshot file is {snapshot['id'][:12]}")
    if filtered:
        raise Failure("the targets document is filtered: give no --kind, --system, --domain, --owner, --label or --platform")
    if not any(annotations_of(raw, ref) for ref in raw):
        # Backstage annotates every entity it serves with its origin: none at all is a copy.
        raise Failure(
            f"no entity of snapshot {snapshot['id'][:12]} carries any annotation: this is not a catalog as Backstage serves it, "
            "but a copy without annotations, such as fixtures/backstage/real-catalog. Its zeros would say nothing: "
            "ingest your catalog into a new, empty directory, or name its snapshot with --snapshot"
        )
    if set(label_counts) != set(LABELS):
        raise Failure(f"`target` counts the labels {', '.join(sorted(label_counts))}: not the eight this script knows; update LABELS")

    by_kind = {kind: [row["ref"] for row in rows if row["kind"] == kind] for kind in KINDS}
    if sum(map(len, by_kind.values())) != len(rows):
        raise Failure("a target is of a kind other than component, api and resource: update KINDS")
    carrying = {label: {kind: [] for kind in KINDS} for label in LABELS}
    for row in rows:
        for label in row["labels"]:
            carrying[label["id"]][row["kind"]].append(row["ref"])
    labels = {}
    for label in LABELS:
        found = sum(map(len, carrying[label].values()))
        if found != label_counts[label]["targets"]:
            raise Failure(f"{label}: {found} rows carry it and labelCounts says {label_counts[label]['targets']}")
        labels[label] = {
            "targets": found,
            "edges": label_counts[label]["edges"],
            **{kind: hints(raw, carrying[label][kind]) for kind in KINDS},
        }

    def carrying_any(kind, wanted):
        return [row["ref"] for row in rows if row["kind"] == kind and any(label["id"] in wanted for label in row["labels"])]

    # The declared providers of each API: the targets of its `api-provision` edges (brief §4.4).
    providers = {}
    for edge in content.get("edges", []):
        if edge.get("class") == "api-provision":
            providers.setdefault(edge["source"], set()).add(edge["target"])
    shared = carrying["shared-api"]["api"]
    single = sorted(next(iter(providers[ref])) for ref in shared if len(providers.get(ref, ())) == 1)

    targets = set().union(*by_kind.values())
    excluded = sorted(
        ref for ref, entity in raw.items() if isinstance(entity, dict) and str(entity.get("kind", "")).lower() == "component" and ref not in targets
    )
    counted = sorted(targets) + excluded
    required = carrying_any("component", REQUIRED_LABELS)
    resources = carrying_any("resource", LABELS)
    thresholds = analysis.get("thresholds", {})
    return {
        "report": "workload-hints",
        "toolVersion": document["toolVersion"],
        "snapshot": {"idPrefix": snapshot["id"][:12], "toolVersion": document["snapshot"].get("toolVersion")},
        "analysis": {
            "excludedTypes": len(analysis.get("excludedTypes", [])),
            "excludedTypesAreDefault": analysis.get("excludedTypes") == DEFAULT_EXCLUDED_TYPES,
            "excludedNodes": sum(analysis.get("excludedCounts", {}).values()),
            "platformEntities": len(analysis.get("platformEntities", [])),
            "thresholds": {name: thresholds[name] for name in sorted(thresholds)},
        },
        "hintKeys": dict(HINT_KEYS),
        "targets": {"total": len(rows), **{kind: hints(raw, by_kind[kind]) for kind in KINDS}},
        "excludedComponents": hints(raw, excluded),
        "labels": labels,
        "candidates": {
            "requiredComponents": {"labels": list(REQUIRED_LABELS), "components": hints(raw, required)},
            "sharedApis": {
                "apis": len(shared),
                "noProvider": sum(1 for ref in shared if not providers.get(ref)),
                "oneProvider": len(single),
                "severalProviders": sum(1 for ref in shared if len(providers.get(ref, ())) > 1),
                "distinctSoleProviders": len(set(single)),
                "soleProviders": hints(raw, single),
            },
            "labelledResources": hints(raw, resources),
            "labelledEdges": len(data.get("edges", [])),
        },
        # Each entity once: a component that is also a sole provider is not counted twice.
        "selectorShapes": {
            "countedEntities": selector_shapes(raw, counted),
            "candidates": selector_shapes(raw, sorted(set(required) | set(single) | set(resources))),
        },
        "otherAnnotationKeys": other_keys(raw, counted, show_keys),
    }


def render(value, indent=0):
    """JSON with two spaces of indentation, an object or a list of scalars on one line."""
    if not isinstance(value, (dict, list)) or not any(isinstance(v, (dict, list)) for v in (value.values() if isinstance(value, dict) else value)):
        return json.dumps(value, ensure_ascii=False)
    pad = " " * (indent + 2)
    if isinstance(value, dict):
        items = [f"{pad}{json.dumps(key, ensure_ascii=False)}: {render(item, indent + 2)}" for key, item in value.items()]
        return "{\n" + ",\n".join(items) + "\n" + " " * indent + "}"
    return "[\n" + ",\n".join(pad + render(item, indent + 2) for item in value) + "\n" + " " * indent + "]"


HINT_COLUMNS = ("entities", "id", "namespace", "selector", "cluster", "any", "id|sel", "id|sel+ns")


def hint_cells(block):
    return [
        block["entities"],
        *(block[name] for name in HINT_KEYS),
        block["anyHint"],
        block["idOrSelector"],
        block["idOrSelectorAndNamespace"],
    ]


def aligned(rows):
    """Rows of cells as text: the first column to the left, numbers to the right."""
    rows = [[str(cell) for cell in row] for row in rows]
    widths = [max(len(row[i]) for row in rows) for i in range(len(rows[0]))]
    return ["  ".join([row[0].ljust(widths[0])] + [cell.rjust(width) for cell, width in zip(row[1:], widths[1:])]).rstrip() for row in rows]


def table(out):
    analysis, candidates, shared, other = out["analysis"], out["candidates"], out["candidates"]["sharedApis"], out["otherAnnotationKeys"]
    default = "the default" if analysis["excludedTypesAreDefault"] else "not the default"
    lines = [
        "Workload hints declared in the catalog (counts only)",
        "",
        f"snapshot {out['snapshot']['idPrefix']}, first ingested by tool {out['snapshot']['toolVersion']}; counted with tool {out['toolVersion']}",
        f"excluded types: {analysis['excludedTypes']} ({default}); nodes excluded: {analysis['excludedNodes']}; platform entities: {analysis['platformEntities']}",
        "thresholds: " + ", ".join(f"{name} {value}" for name, value in analysis["thresholds"].items()),
        "",
        "Columns: id, namespace, selector and cluster are the annotations",
        *(f"  {key}" for key in out["hintKeys"].values()),
        "any is one of the first three; id|sel is id or selector; id|sel+ns is that and the namespace.",
        "",
        f"Targets: {out['targets']['total']}",
        *aligned(
            [
                ["", *HINT_COLUMNS],
                *([kind, *hint_cells(out["targets"][kind])] for kind in KINDS),
                ["component, excluded type", *hint_cells(out["excludedComponents"])],
            ]
        ),
        "",
        "Labelled targets, per label and kind",
        *aligned(
            [
                ["", *HINT_COLUMNS],
                *(
                    [f"{label} {kind}", *hint_cells(block[kind])]
                    for label, block in out["labels"].items()
                    for kind in KINDS
                    if block[kind]["entities"]
                ),
            ]
        ),
        "",
        "Labelled dependency edges (no proposal: brief §4.4)",
        *aligned([["", "edges"], *([label, block["edges"]] for label, block in out["labels"].items())]),
        "",
        "Candidates of the first iteration (brief §4.4)",
        *aligned(
            [
                ["", *HINT_COLUMNS],
                ["components with " + ", ".join(candidates["requiredComponents"]["labels"]), *hint_cells(candidates["requiredComponents"]["components"])],
                ["sole providers of shared-api APIs", *hint_cells(shared["soleProviders"])],
                ["labelled resources", *hint_cells(candidates["labelledResources"])],
            ]
        ),
        f"shared-api APIs: {shared['apis']}; with no declared provider {shared['noProvider']}, with one {shared['oneProvider']}"
        f" ({shared['distinctSoleProviders']} distinct providers), with several {shared['severalProviders']}",
        f"dependency edges carrying a label: {candidates['labelledEdges']}",
        "",
        "Declared label selectors, by shape (the export of the design takes one key=value only)",
        *aligned(
            [
                ["", "entities", "one key=value", "several", "set-based or other", "blank"],
                *(
                    [name, block["entities"], *(block[shape] for shape in SELECTOR_SHAPES)]
                    for name, block in (
                        ("targets and components of an excluded type", out["selectorShapes"]["countedEntities"]),
                        ("candidates of the first iteration, each once", out["selectorShapes"]["candidates"]),
                    )
                ),
            ]
        ),
        "",
        "Other annotation keys containing " + ", ".join(other["matching"]),
        f"distinct keys: {other['distinctKeys']}; entities carrying one: {other['entitiesWithOne']}; "
        + ", ".join(f"{pattern} {number}" for pattern, number in other["byPattern"].items()),
    ]
    if other["keysShown"] and not other["keys"]:
        lines.append("no such key")
    elif other["keysShown"]:
        lines += aligned([["key", "entities", "components"], *([entry["key"], entry["entities"], entry["components"]] for entry in other["keys"])])
    else:
        lines.append("keys not shown: --show-annotation-keys prints them (a key can be identifying)")
    return "\n".join(lines) + "\n"


def main(arguments):
    pass_through = []
    if "--" in arguments:
        cut = arguments.index("--")
        arguments, pass_through = arguments[:cut], arguments[cut + 1 :]
    parser = argparse.ArgumentParser(
        prog="count-workload-hints.py",
        usage="%(prog)s [options] [-- options of `target targets`]",
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
        add_help=False,
    )
    parser.add_argument("-h", "--help", action="store_true")
    parser.add_argument("--data-dir", default=os.environ.get("TARGET_DATA_DIR") or "data")
    parser.add_argument("--snapshot", default="latest")
    parser.add_argument("--targets-json")
    parser.add_argument("--target-bin", default="target")
    parser.add_argument("--format", choices=("json", "table"), default="json")
    parser.add_argument("--show-annotation-keys", action="store_true")
    options = parser.parse_args(arguments)
    if options.help:
        print(__doc__)
        return 0
    refused = [word for word in pass_through if word.split("=", 1)[0] in REFUSED_PASS_THROUGH]
    if refused:
        parser.error(f"{refused[0]} cannot follow `--`: the counts are of the whole snapshot, and this script sets the snapshot and the format")
    if options.targets_json and pass_through:
        parser.error("--targets-json runs no `target`: nothing can follow `--`")

    path = snapshot_path(Path(options.data_dir), options.snapshot)
    snapshot = read_json(path, "the snapshot file")
    if not isinstance(snapshot, dict):
        raise Failure(f"{path} is not a snapshot file")
    if options.targets_json:
        document = read_json(options.targets_json, "the targets document")
    else:
        document = run_targets(options.target_bin, path, pass_through)
    out = count(snapshot, document, options.show_annotation_keys)
    sys.stdout.write(table(out) if options.format == "table" else render(out) + "\n")
    return 0


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except Failure as failure:
        sys.exit(f"count-workload-hints: {failure}")
