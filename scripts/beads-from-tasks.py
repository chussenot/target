#!/usr/bin/env python3
"""Create one bead per task of an OpenSpec tasks.md, with its real blockers.

Run again after the plan changes: existing beads get their text and blockers updated,
missing ones are created. Usage: scripts/beads-from-tasks.py <change>
Each `## N. Title` becomes the epic <prefix>-N and each `- [ ] N.M text; verify ...`
becomes its child <prefix>-N.M (bd numbers children in creation order), blocked by the
tasks listed for it in the change's `blockers`. The prefix is per change, so that the
task numbers of two changes never meet: `tgt-2.5` is task 2.5 of target-mvp, `tgt-xp-2.5`
task 2.5 of experiment-proposals.
"""
import json
import re
import subprocess
import sys

XP_CONTRACT = "experiment-proposal-contract"

# Per change: the id prefix; where its files are (default openspec/changes/<change>); which
# capability specs a task implements, by task number, and by slice when the task is not
# listed; what must be finished before a task can start, real blockers only; and what a
# slice waits for: slices, by number, or tasks, by number with a dot. A blocked epic blocks
# its tasks.
PLANS = {
    # Archived, every bead closed: kept as the record of how its beads were made.
    "target-mvp": {
        "prefix": "tgt",
        "root": "openspec/changes/archive/2026-12-30-target-mvp",
        "specs": {
            "1.2": ["snapshot-management", "canonical-graph-model"], "1.3": ["graph-analytics"],
            "1.4": ["canonical-graph-model"], "1.5": ["canonical-graph-model"],
            "1.6": ["snapshot-management"], "1.7": ["catalog-ingestion"],
            "1.8": ["catalog-ingestion", "snapshot-management"], "1.9": ["catalog-coverage"],
            "1.10": ["catalog-ingestion", "snapshot-management"],
            "2.9": ["snapshot-management"], "2.10": ["target-dossier", "snapshot-management"],
            "4.5": ["topology-visualization", "http-api"], "5.3": ["http-api"],
            "2.8": ["graph-analytics", "snapshot-management"],
        },
        "default": {"2": ["graph-analytics"], "3": ["http-api"],
                    "4": ["topology-visualization"]},
        "blockers": {
            "1.2": ["1.1"], "1.3": ["1.1"], "1.4": ["1.2", "1.3"], "1.5": ["1.4"],
            "1.6": ["1.2"], "1.7": ["1.1", "1.3"], "1.8": ["1.4", "1.5", "1.6", "1.7"],
            "1.9": ["1.8"], "1.10": ["1.9"], "1.11": ["1.10"], "1.12": ["1.11"],
            "2.1": ["1.11"], "2.2": ["2.1"], "2.3": ["2.2"], "2.4": ["2.2"], "2.5": ["2.2"],
            "2.6": ["2.2"], "2.7": ["2.3", "2.4", "2.5"], "2.8": ["2.3", "2.4"],
            "2.9": ["1.11"], "2.10": ["2.7", "2.13"], "2.11": ["2.7", "2.8", "2.13"],
            "2.12": ["2.6", "2.9", "2.10", "2.11"], "2.13": ["2.7"],
            "3.1": ["2.12"], "3.2": ["3.4"], "3.3": ["3.4"], "3.4": ["3.1"],
            "3.5": ["3.2", "3.3"], "3.6": ["3.5"],
            "4.1": ["3.6"], "4.2": ["4.1"], "4.3": ["4.2"], "4.4": ["4.1"],
            "4.5": ["4.3", "4.4"], "4.6": ["4.5"],
            "5.1": ["5.2"], "5.2": ["4.6"], "5.3": ["4.6"], "5.4": ["5.1", "5.2", "5.3"],
        },
        # Epic 2 does not wait for epic 1: the data gate (1.12) is the operator's and stays
        # open while Slice 2 proceeds (docs/explanation/reviews/gate-2.md, decision 1).
        "epics": {"3": ["2"], "4": ["3"], "5": ["4"]},
    },
    "experiment-proposals": {
        "prefix": "tgt-xp",
        "specs": {
            "1.2": ["litmus-export"],
            "2.1": ["proposal-generation", "execution-results"],
            "3.3": ["litmus-export", "execution-results"],
            "4.4": [XP_CONTRACT],
            "5.1": ["http-api"], "5.2": ["http-api"], "5.3": ["http-api"],
            "5.4": ["http-api"], "5.5": ["http-api"], "5.10": ["http-api"],
            "5.9": ["topology-visualization", "http-api"],
            "5.11": ["http-api", "topology-visualization"],
            "6.1": ["litmus-export", "execution-results"],
            "6.2": [XP_CONTRACT, "proposal-generation", "litmus-export", "execution-results",
                    "http-api", "topology-visualization"],
            "6.5": [XP_CONTRACT, "proposal-generation", "litmus-export", "execution-results",
                    "http-api", "topology-visualization"],
            "1.1": [], "1.11": [], "6.3": [], "6.4": [], "6.6": [],
        },
        "default": {"1": [XP_CONTRACT], "2": ["proposal-generation"], "3": ["litmus-export"],
                    "4": ["execution-results"], "5": ["topology-visualization"]},
        # No slice waits for a whole slice (docs/explanation/reviews/gate-3.md, M7): a task
        # names the tasks it needs, in its slice or not. The documentation task of a slice
        # (1.10, 2.7, 3.11, 4.8, 5.11) then blocks the close of its own slice and the
        # independent review, 6.5, which reads the documentation; no task of a later slice.
        "blockers": {
            # 1.1 is Gate 3, the operator's. 1.11 settles the version every artefact copies.
            "1.11": ["1.1"], "1.2": ["1.1", "1.11"], "1.3": ["1.2"], "1.4": ["1.3"],
            "1.5": ["1.4"], "1.6": ["1.5"], "1.7": ["1.5"], "1.8": ["1.6", "1.7"],
            "1.9": ["1.6", "1.7"], "1.10": ["1.8", "1.9"],
            # 2.1 is catalog fixtures: none of the contract, but their files hold a version.
            "2.1": ["1.11"], "2.2": ["2.1", "1.6"], "2.3": ["2.1", "1.6"],
            "2.4": ["2.1", "1.6"], "2.5": ["2.2", "2.3", "2.4", "1.7"], "2.6": ["2.5"],
            "2.7": ["2.6"],
            # 3.1 to 3.3 need no line of the contract: they retire the risks of the Litmus
            # run right after the gate, and 3.3 can still amend an ADR before code reads it.
            "3.1": ["1.1"], "3.2": ["1.1"], "3.3": ["3.2"],
            "3.4": ["3.1", "3.3", "1.6", "1.7"], "3.5": ["3.4"], "3.6": ["3.4"],
            "3.7": ["3.5", "3.6"], "3.8": ["3.7"], "3.9": ["3.1", "3.8"],
            "3.10": ["3.2", "3.8"], "3.11": ["3.9", "3.10"],
            # 4.2 reads the role of a probe from the name 3.5 gives it; 4.5 needs the origin
            # of 2.3 on the fixtures of 2.1.
            "4.1": ["3.3", "1.5"], "4.2": ["4.1", "3.5"], "4.3": ["4.2"],
            "4.4": ["4.1", "1.6"], "4.5": ["2.1", "2.3"], "4.6": ["4.3", "4.4", "4.5"],
            "4.7": ["4.6"], "4.8": ["4.7"],
            # 5.1, the splice ADR 0019 left unrun, needs the schema file of 1.8 and nothing else.
            "5.1": ["1.8"], "5.2": ["5.1", "4.6"], "5.3": ["5.1", "2.6"],
            "5.4": ["5.2", "3.8", "4.3"], "5.5": ["5.3", "5.4"], "5.6": ["5.5"],
            "5.7": ["5.6"], "5.8": ["5.7"], "5.9": ["5.8"], "5.10": ["5.2"],
            "5.11": ["5.9", "5.10"],
            "6.1": ["3.10", "4.3"], "6.2": ["6.1", "5.9", "4.7"],
            # 6.3 writes a tutorial on fixtures with the commands of Slices 2 to 4.
            "6.3": ["2.6", "3.8", "4.6"], "6.4": ["6.2", "6.3"],
            "6.5": ["6.4", "1.10", "2.7", "3.11", "4.8", "5.11"], "6.6": ["6.5"],
        },
        # Every slice but the first waits for the gate bead and for nothing else, so that
        # nothing is ready before Gate 3 is recorded.
        "epics": {"2": ["1.1"], "3": ["1.1"], "4": ["1.1"], "5": ["1.1"], "6": ["1.1"]},
    },
    "agent-tools": {
        "prefix": "tgt-mcp",
        "specs": {"1.1": [], "2.1": ["http-api"]},
        "default": {n: ["agent-tools"] for n in "1234"},
        "blockers": {
            "1.2": ["1.1"], "1.3": ["1.2"], "1.4": ["1.3"],
            "2.1": ["1.1"], "2.2": ["1.4"], "2.3": ["2.2"], "2.4": ["2.2"],
            "2.5": ["2.1", "2.2"],
            "3.1": ["2.2"], "3.2": ["2.2"],
            "4.1": ["2.3", "2.4", "2.5", "3.1", "3.2"], "4.2": ["4.1"], "4.3": ["4.2"],
            "4.4": ["4.3"],
        },
        "epics": {"2": ["1.1"], "3": ["1.1"], "4": ["1.1"]},
    },
}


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
    plan = PLANS[change]
    prefix = plan["prefix"]
    root = plan.get("root", f"openspec/changes/{change}")
    existing = {i["id"] for i in json.loads(bd("list", "--all", "--limit", "0", "--json") or "[]")}
    deferred = []
    for item in tasks(root):
        if item[0] == "epic":
            _, number, title = item
            epic = f"{prefix}-{number}"
            waits_for = {f"{prefix}-{e}" for e in plan["epics"].get(number, [])}
            if epic in existing:
                current = {d["id"] for d in json.loads(bd("dep", "list", epic, "--json") or "[]")
                           if d.get("dependency_type") == "blocks"}
                for gone in sorted(current - waits_for):
                    bd("dep", "remove", epic, gone)
            else:
                bd("create", title, "--id", epic, "-t", "epic", "-p", "1",
                   "--spec-id", f"{root}/tasks.md",
                   "-d", f"{title}. Tasks {number}.x of {root}/tasks.md.")
                current = set()
            # What a slice waits for may be a task created further down: add these at the end.
            deferred += [(epic, new) for new in sorted(waits_for - current)]
            continue
        _, number, what, verify = item
        slice_number = number.split(".")[0]
        bead = f"{prefix}-{number}"
        specs = plan["specs"].get(number, plan["default"].get(slice_number, []))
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
        blockers = [f"{prefix}-{b}" for b in plan["blockers"].get(number, [])]
        if bead in existing:
            bd("update", bead, "--title", title, "-d", description, "--acceptance", acceptance)
            current = {d["id"] for d in json.loads(
                bd("dep", "list", bead, "--json") or "[]") if d["id"] != f"{prefix}-{slice_number}"}
            for gone in sorted(current - set(blockers)):
                bd("dep", "remove", bead, gone)
            # A blocker may be a task created further down the plan: add these at the end.
            deferred += [(bead, new) for new in sorted(set(blockers) - current)]
        else:
            created = bd("create", title, "--parent", f"{prefix}-{slice_number}", "-t", "task",
                         "-p", "2", "--silent", "--spec-id", f"{root}/tasks.md",
                         "-d", description, "--acceptance", acceptance)
            assert created == bead, created
            deferred += [(bead, new) for new in blockers]
        print(bead)
    for bead, blocker in deferred:
        bd("dep", "add", bead, blocker)


main()
