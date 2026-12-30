#!/usr/bin/env python3
"""Create one bead per task of an OpenSpec tasks.md, with its real blockers.

Run again after the plan changes: existing beads get their text and blockers updated,
missing ones are created. Usage: scripts/beads-from-tasks.py <change>
Each `## N. Title` becomes the epic <prefix>-N and each `- [ ] N.M text; verify ...`
becomes its child <prefix>-N.M (bd numbers children in creation order), blocked by the
tasks listed for it in BLOCKERS. A slice starts when the one before it has ended.
"""
import json
import re
import subprocess
import sys

PREFIX = "tgt"

# Which capability specs a task implements, by task number.
SPECS = {
    "1.2": ["snapshot-management", "canonical-graph-model"], "1.3": ["graph-analytics"],
    "1.4": ["canonical-graph-model"], "1.5": ["canonical-graph-model"],
    "1.6": ["snapshot-management"], "1.7": ["catalog-ingestion"],
    "1.8": ["catalog-ingestion", "snapshot-management"], "1.9": ["catalog-coverage"],
    "1.10": ["catalog-ingestion", "snapshot-management"],
    "2.9": ["snapshot-management"], "2.10": ["target-dossier", "snapshot-management"],
    "4.5": ["topology-visualization", "http-api"], "5.3": ["http-api"],
    "2.8": ["graph-analytics", "snapshot-management"],
}
# What must be finished before a task can start. Real blockers only.
BLOCKERS = {
    "1.2": ["1.1"], "1.3": ["1.1"], "1.4": ["1.2", "1.3"], "1.5": ["1.4"], "1.6": ["1.2"],
    "1.7": ["1.1", "1.3"], "1.8": ["1.4", "1.5", "1.6", "1.7"], "1.9": ["1.8"], "1.10": ["1.9"],
    "1.11": ["1.10"], "1.12": ["1.11"],
    "2.1": ["1.11"], "2.2": ["2.1"], "2.3": ["2.2"], "2.4": ["2.2"], "2.5": ["2.2"],
    "2.6": ["2.2"], "2.7": ["2.3", "2.4", "2.5"], "2.8": ["2.3", "2.4"], "2.9": ["1.11"],
    "2.10": ["2.7", "2.13"], "2.11": ["2.7", "2.8", "2.13"],
    "2.12": ["2.6", "2.9", "2.10", "2.11"], "2.13": ["2.7"],
    "3.1": ["2.12"], "3.2": ["3.4"], "3.3": ["3.4"], "3.4": ["3.1"], "3.5": ["3.2", "3.3"],
    "3.6": ["3.5"],
    "4.1": ["3.6"], "4.2": ["4.1"], "4.3": ["4.2"], "4.4": ["4.1"], "4.5": ["4.3", "4.4"],
    "4.6": ["4.5"],
    "5.1": ["5.2"], "5.2": ["4.6"], "5.3": ["4.6"], "5.4": ["5.1", "5.2", "5.3"],
}
DEFAULT = {"2": ["graph-analytics"], "3": ["http-api"], "4": ["topology-visualization"]}


def bd(*args, check=True):
    out = subprocess.run(["bd", *args], check=check, capture_output=True, text=True)
    return out.stdout.strip()


def tasks(root):
    """Yield ("epic", number, title) and ("task", number, what, verify) in plan order."""
    for line in open(f"{root}/tasks.md", encoding="utf-8"):
        heading = re.match(r"## (\d+)\. (.+)", line)
        task = re.match(r"- \[[ xX]\] (\d+\.\d+) (.+)", line)
        if heading:
            yield ("epic", heading.group(1), heading.group(2))
        elif task:
            what, _, verify = task.group(2).partition("; verify ")
            yield ("task", task.group(1), what, verify)


def main():
    change = sys.argv[1]
    root = f"openspec/changes/{change}"
    existing = {i["id"] for i in json.loads(bd("list", "--all", "--limit", "0", "--json") or "[]")}
    deferred = []
    for item in tasks(root):
        if item[0] == "epic":
            _, number, title = item
            epic = f"{PREFIX}-{number}"
            if epic in existing:
                continue
            args = ["create", title, "--id", epic, "-t", "epic", "-p", "1",
                    "--spec-id", f"{root}/tasks.md",
                    "-d", f"{title}. Tasks {number}.x of {root}/tasks.md."]
            # Epic 2 does not wait for epic 1: the data gate (1.12) is the operator's and
            # stays open while Slice 2 proceeds (docs/explanation/reviews/gate-2.md, decision 1).
            if number not in ("1", "2"):
                args += ["--deps", f"{PREFIX}-{int(number) - 1}"]
            bd(*args)
            continue
        _, number, what, verify = item
        slice_number = number.split(".")[0]
        bead = f"{PREFIX}-{number}"
        specs = SPECS.get(number, DEFAULT.get(slice_number, []))
        refs = "".join(f"\n- {root}/specs/{s}/spec.md" for s in specs)
        title = f"{number} {what[:90]}"
        description = (
            f"Task {number} of {root}/tasks.md.\n\n{what}.\n\n"
            f"Read first: docs/explanation/architecture.md, the ADRs it cites, {root}/design.md"
            + (f"\n\nSpecs this task implements (the requirements its verification names):{refs}"
               if refs else "")
        )
        acceptance = (
            (f"Verify {verify}. " if verify else "")
            + "`mise run check` passes. No test is weakened to pass. "
            "The task is ticked in tasks.md."
        )
        blockers = [f"{PREFIX}-{b}" for b in BLOCKERS.get(number, [])]
        if bead in existing:
            bd("update", bead, "--title", title, "-d", description, "--acceptance", acceptance)
            current = {d["id"] for d in json.loads(
                bd("dep", "list", bead, "--json") or "[]") if d["id"] != f"{PREFIX}-{slice_number}"}
            for gone in current - set(blockers):
                bd("dep", "remove", bead, gone)
            # A blocker may be a task created further down the plan: add these at the end.
            deferred += [(bead, new) for new in set(blockers) - current]
        else:
            args = ["create", title, "--parent", f"{PREFIX}-{slice_number}", "-t", "task",
                    "-p", "2", "--silent", "--spec-id", f"{root}/tasks.md", "-d", description,
                    "--acceptance", acceptance]
            if blockers:
                args += ["--deps", ",".join(blockers)]
            created = bd(*args)
            assert created == bead, created
        print(bead)
    for bead, blocker in deferred:
        bd("dep", "add", bead, blocker)


main()
