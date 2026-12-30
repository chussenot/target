---
title: "ADR 0011: Blast radius is an upper bound over declared dependencies only"
description: "Tightens brief §3.3 and §6 wording."
audience: contributors
status: approved
updated: 2026-12-30
---

# ADR 0011: Blast radius is an upper bound over declared dependencies only

## Context

§3.3 calls blast radius an upper bound. That holds only for the declared graph. Undeclared
dependencies (DNS, identity, message bus, anything nobody wrote down) make real impact possibly
**larger**. A bare "upper bound" reads as "it cannot be worse than this".

## Decision

Every output writes "upper bound over declared dependencies". Dossier unknowns always include
undeclared and implicit infrastructure dependencies. Coverage is shown next to the number.

## Alternatives

| Option | Price |
|---|---|
| Qualified wording (chosen) | Longer label |
| "Upper bound" (brief as written) | Invites a false sense of safety |
