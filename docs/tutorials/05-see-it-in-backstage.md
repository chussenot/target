---
title: See it in Backstage
description: Start target serve and the Backstage test application, open the Targets view, read a dossier, run a what-if and explore the topology with the mouse.
audience: users, contributors
status: active
updated: 2026-12-30
---

# See it in Backstage

At the end of this lesson you will have used the analysis of the previous lessons in a browser,
inside Backstage: the ranked table, a dossier, a what-if and the graph around the shared database.

It takes about fifteen minutes, and longer the first time, while the Node dependencies are
downloaded.

## Before you start

Do [Your first analysis](01-your-first-analysis.md) first. You also need `curl`, `openssl` and a
browser on the same machine. In a terminal at the root of the repository, set the path and the
data directory as you did there, and ingest the fixture:

```sh
export PATH="$(cargo metadata --format-version 1 | jq -r .target_directory)/release:$PATH"
export TARGET_DATA_DIR="$HOME/target-tutorial"
target ingest --from-file fixtures/backstage/shared-database
```

```text
snapshot 4745972665a3131640f6d21b89d1723e8aa4d671682f1c12206ae5d4b1c03ec7
status: already stored, file left untouched, last-seen time updated
[...]
```

## 1. Start the service

Generate a token, then start the service as in the previous lesson:

```sh
export TARGET_API_TOKEN="$(openssl rand -hex 32)"
target serve --listen 127.0.0.1:8793 2> "$HOME/target-serve.log" &
serve_pid=$!
sleep 1
curl -s http://127.0.0.1:8793/readyz; echo
```

```json
{"status":"ready"}
```

## 2. Start Backstage

The repository has a small Backstage application for tests, with the TARGET plugin installed. Tell
it where the service is, and start it from the same terminal, so that it has the same token:

```sh
export TARGET_URL="http://127.0.0.1:8793"
export TARGET_CATALOG_TOKEN="$(openssl rand -hex 32)"
mise run backstage-start > "$HOME/target-backstage.log" 2>&1 &
backstage_pid=$!
until curl -fs -o /dev/null http://localhost:7007/target; do sleep 2; done
grep -o 'Listening on .*' "$HOME/target-backstage.log"
```

The task installs, tests and builds the application before it starts it: wait for the last line.
It takes a minute or two when the dependencies are already there.

```text
Listening on 127.0.0.1:7007 
```

If the line does not come, the reason is at the end of `$HOME/target-backstage.log`.

## 3. Open the Targets view

Open <http://localhost:7007/target> in your browser and select **Enter** to come in as a guest.

![The Targets view: db is the first of the ten targets](images/targets.png)

Check three things on the page:

- the snapshot id under the tabs starts with `4745972665a3`: it is the one you ingested;
- above the table, "10 of 10 matching targets shown";
- `db` is the first row, with the labels "Potential SPOF" and "Shared resource" and a blast radius
  of 5, "upper bound over declared dependencies".

This is the table of `target targets`.

## 4. Sort and filter the table

1. Select the header **Fan-in**. `db` stays first, with 4: it is what most entities require
   directly.
2. Open the list **Kind** and choose **Resource (1)**. The page says "1 of 1 matching targets
   shown", and only `db` is left.
3. Select **Clear facets**. The ten targets are back.

## 5. Read the dossier

Select the name `db`. Its dossier opens above the table:

![The dossier of db, with its labels and their evidence](images/dossier.png)

Scroll through it. You know its sections from the second lesson: the labels and their evidence, the
impact, the exposure, the surfaces to probe, the questions, the unknowns and the confidence.

## 6. Run a what-if

At the end of the dossier, `db` is already chosen for removal. Select **Run the what-if**. The
result starts with these words:

> Nothing was modified

and its first table says:

| Count (upper bound over declared dependencies) | Before | After |
|---|---|---|
| Entities that lose a required dependency | 0 | 5 |

These are the four direct dependents and `w`, as in the third lesson.

## 7. Explore the topology

Go back to the top of the dossier and select **Open in the Topology Explorer**. The explorer opens
centred on `db` and draws what is one dependency away:

![The Topology Explorer centred on db, with o1 selected](images/explorer.png)

1. Follow the arrows. Each one goes from the entity that requires to the entity that is required,
   so all four point to `db`.
2. Under the drawing, find "The same neighborhood as text" and select `o1`. A panel "Selected: o1"
   shows its declared owner, `group:default/team-orders`, and "1 more not shown".
3. In that panel, select **Expand its neighbors**. `w`, which requires `o1`, joins the drawing.

## 8. See what a stopped service looks like

Stop the service, but not Backstage:

```sh
kill "$serve_pid"
wait "$serve_pid"
curl -s -o /dev/null http://127.0.0.1:8793/readyz || echo "the service is stopped"
```

```text
the service is stopped
```

Reload the page in the browser. It says "TARGET is unavailable" and offers **Retry**. It shows no
table and no graph, rather than old values.

## 9. Stop Backstage

```sh
kill "$backstage_pid"
while curl -s -o /dev/null http://localhost:7007/; do sleep 1; done
echo "Backstage is stopped"
```

```text
Backstage is stopped
```

Remove the logs and the tokens:

```sh
rm "$HOME/target-serve.log" "$HOME/target-backstage.log"
unset TARGET_API_TOKEN TARGET_CATALOG_TOKEN TARGET_URL
```

## What you have

- the two views of the plugin, used on a snapshot you made;
- the same numbers in the terminal, over HTTP and in Backstage, because all three read the same
  snapshot.

## Where to go next

- The next lesson, [Deploy it on a local Kubernetes cluster](06-deploy-on-a-local-cluster.md).
- [Install the plugin in your Backstage](../how-to/install-the-plugin.md).
- [The Backstage plugin](../reference/plugin.md): its addresses and its proxy entry.
- [Run the plugin in a browser](../how-to/run-the-plugin-in-a-browser.md): for those who change its
  code.
- [ADR 0007](../explanation/decisions/0007-two-views.md): why there are two views.
