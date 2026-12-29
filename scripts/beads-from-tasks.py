#!/usr/bin/env python3
"""Create one bead per task of an OpenSpec tasks.md, with its real blockers.

Run once per change, on an empty database: scripts/beads-from-tasks.py <change>
Each `## N. Title` becomes the epic <prefix>-N and each `- [ ] N.M text; verify ...`
becomes its child <prefix>-N.M (bd numbers children in creation order), blocked by the
tasks listed for it in BLOCKERS. A slice starts when the one before it has ended.
"""
import re
import subprocess
import sys

PREFIX = "tgt"

# Which capability specs a task implements, by task number.
SPECS = {
    "1.2": ["snapshot-management", "canonical-graph-model"],
    "1.4": ["canonical-graph-model"], "1.5": ["canonical-graph-model"],
    "1.6": ["snapshot-management"], "1.7": ["catalog-ingestion"],
    "1.8": ["catalog-ingestion", "snapshot-management"], "1.9": ["catalog-coverage"],
    "1.10": ["catalog-ingestion", "snapshot-management"],
    "2.9": ["snapshot-management"], "2.10": ["target-dossier"],
    "4.5": ["topology-visualization", "http-api"],
}
# What must be finished before a task can start. Real blockers only.
BLOCKERS = {
    "1.2": ["1.1"], "1.3": ["1.1"], "1.4": ["1.2", "1.3"], "1.5": ["1.4"], "1.6": ["1.2"],
    "1.7": ["1.1"], "1.8": ["1.4", "1.5", "1.6", "1.7"], "1.9": ["1.8"], "1.10": ["1.9"],
    "1.11": ["1.10"],
    "2.1": ["1.11"], "2.2": ["2.1"], "2.3": ["2.2"], "2.4": ["2.2"], "2.5": ["2.2"],
    "2.6": ["2.2"], "2.7": ["2.3", "2.4", "2.5"], "2.8": ["2.3", "2.4"], "2.9": ["1.11"],
    "2.10": ["2.7"], "2.11": ["2.7", "2.8"], "2.12": ["2.6", "2.9", "2.10", "2.11"],
    "3.1": ["2.12"], "3.2": ["3.1"], "3.3": ["3.1"], "3.4": ["3.1"], "3.5": ["3.2", "3.3"],
    "3.6": ["3.4", "3.5"],
    "4.1": ["3.6"], "4.2": ["4.1"], "4.3": ["4.2"], "4.4": ["4.1"], "4.5": ["4.3", "4.4"],
    "4.6": ["4.5"],
    "5.1": ["4.6"], "5.2": ["4.6"], "5.3": ["4.6"], "5.4": ["5.1", "5.2", "5.3"],
}
DEFAULT = {"2": ["graph-analytics"], "3": ["http-api"], "4": ["topology-visualization"]}


def bd(*args):
    out = subprocess.run(["bd", *args], check=True, capture_output=True, text=True)
    return out.stdout.strip()


def main():
    change = sys.argv[1]
    root = f"openspec/changes/{change}"
    epic = None
    for line in open(f"{root}/tasks.md", encoding="utf-8"):
        heading = re.match(r"## (\d+)\. (.+)", line)
        task = re.match(r"- \[ \] (\d+)\.(\d+) (.+)", line)
        if heading:
            epic = f"{PREFIX}-{heading.group(1)}"
            args = ["create", heading.group(2), "--id", epic, "-t", "epic", "-p", "1",
                    "--spec-id", f"{root}/tasks.md",
                    "-d", f"{heading.group(2)}. Tasks {heading.group(1)}.x of {root}/tasks.md."]
            if heading.group(1) != "1":
                args += ["--deps", f"{PREFIX}-{int(heading.group(1)) - 1}"]
            bd(*args)
        elif task:
            number = f"{task.group(1)}.{task.group(2)}"
            what, _, verify = task.group(3).partition("; verify ")
            specs = SPECS.get(number, DEFAULT.get(task.group(1), []))
            refs = "".join(f"\n- {root}/specs/{s}/spec.md" for s in specs)
            description = (
                f"Task {number} of {root}/tasks.md.\n\n{what}.\n\n"
                f"Read first: docs/architecture.md, the ADRs it cites, {root}/design.md"
                + (f"\n\nSpecs this task implements:{refs}" if refs else "")
            )
            acceptance = (
                (f"Verify {verify}. " if verify else "")
                + "`mise run check` passes. No test is weakened to pass. "
                "The task is ticked in tasks.md."
            )
            args = ["create", f"{number} {what[:90]}", "--parent", epic, "-t", "task", "-p", "2", "--silent",
                    "--spec-id", f"{root}/tasks.md", "-d", description,
                    "--acceptance", acceptance]
            blockers = [f"{PREFIX}-{b}" for b in BLOCKERS.get(number, [])]
            if blockers:
                args += ["--deps", ",".join(blockers)]
            created = bd(*args)
            assert created == f"{epic}.{task.group(2)}", created
            print(created)


main()
