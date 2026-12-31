---
title: "ADR 0020: Proposals are files in a directory the service only reads, and TARGET records no approval"
description: "Confirms change brief §5.3 and prices how the directory reaches the container."
audience: contributors
status: approved
updated: 2026-12-31
---

# ADR 0020: Proposals are files in a directory the service only reads, and TARGET records no approval

## Context

[Change brief](../brief-experiment-proposals.md) §5.3. Creating, completing and approving a
proposal are writes, and the service answers `GET` only
([ADR 0003](0003-plugin-and-proxy.md)). The proxy forwards no identity: a write route could
not tell who approves ([ADR 0008](0008-service-token-visibility.md)). There is no database
([ADR 0005](0005-snapshot-files.md)).

Evidence: [Workload hints and downloads](../studies/workload-hints-and-downloads.md), "The
proxy": a `GET` through the Backstage proxy returns YAML, JSON and binary bodies byte for
byte, and a request without the bearer token gets 401. The deployment as built
([architecture](../architecture.md) §9): one replica, a read-only root filesystem, one
writable data directory, two secrets. Of the three ways below of bringing a
directory into the pod, a ConfigMap and a volume were run on kind on 2026-12-31; git-sync was not.

## Decision

Confirm §5.3, option 1.

- A proposal is a file, `<anything>.yaml` or `.json`, in a **proposals directory**. A result
  is a file beside it ([ADR 0025](0025-results-come-in-by-file.md)). The directory is meant
  to be a checkout of a git repository; nothing in TARGET requires git.
- A person creates or completes a proposal by changing a file. **The review and the merge of
  that change are the approval.** TARGET records no approval, shows none, and cannot enforce
  one: `safety.approvalRequired` in a proposal is a declaration for whoever executes it.
- `target serve --proposals-dir <dir>` (`TARGET_PROPOSALS_DIR`) reads the directory and never
  writes to it, creates nothing in it and takes no lock. The data directory stays the only
  writable path. Without the option, the service answers drafts, and the routes of stored
  proposals answer an empty list that says no directory is configured.
- The files are **untrusted input**, like the catalog: read with the limits of the YAML
  reader, a bound on the number of files and on the size of each, unknown fields refused, a
  file that does not parse listed with its reason and never served. The plugin renders their
  text, never HTML.
- Every signed-in user sees every stored proposal, as for the graph (ADR 0008).
- The command line writes files only where the caller says: `proposal draft` to standard
  output, `proposal export -o <dir>`, `result attach` beside the proposal it was given.

How the directory reaches the container is the operator's choice, and TARGET builds none of the three:

| Way | Price |
|---|---|
| A git-sync sidecar on a shared `emptyDir`, mounted read-only in `target` | a second container to pin and patch, and a read credential for the repository in the pod, where there are two secrets today; egress to the git host, where egress is the catalog only |
| A ConfigMap written by the pipeline of the proposals repository | no new container and no credential in the pod; one mebibyte in all, and the pipeline needs the right to write a ConfigMap in the namespace |
| A volume filled outside the cluster | nothing new in the pod; a procedure nobody owns, and a directory that silently stops following the repository |

## Alternatives

| Option | Price |
|---|---|
| Files, read-only service (chosen) | No approval is recorded or enforced by TARGET. A deployment cost, above, before the plugin shows one stored proposal. What the plugin shows is as old as the last sync, and nothing in TARGET says how old that is. Completing a draft leaves the plugin: copy the YAML, change a file, open a merge request |
| Service-side store with write routes | The plugin could save and approve. Reverses ADR 0003. The service must know the caller: a Backstage backend plugin or forwarded identity, an audit trail, and a store with concurrency. Until then any signed-in user approves anything |
| A database | Rejected by ADR 0005 and brief §5.3: schema and migrations, for a few dozen documents that want review by diff |
| Proposals in the catalog, as entities or annotations | Review happens where the catalog lives. TARGET would read its own input from the system it analyses, the snapshot id would move with every proposal, and the catalog is not where experiments are reviewed |

## Consequences

- The documentation says in plain words that TARGET records no approval, in the how-to and in
  the package README.
- A proposal names a namespace, a selector, in-cluster addresses and a service account. The
  directory and the repository behind it need the protection the snapshot volume needs
  ([risks](../risks.md), R42).
- `deploy/kubernetes` gains an optional read-only mount and no sidecar. The smoke test covers
  the mount.
- Acceptance point 10, "the service saw `GET` only", stays true by construction: no route is
  added for another method.
