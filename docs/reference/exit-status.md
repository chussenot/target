---
title: Exit status
description: The exit statuses of target and what each says about standard output, standard error and the stored files.
audience: users
status: active
updated: 2026-12-31
---

# Exit status

The same for every command.

| Status | Means | Standard error | Stored |
|---|---|---|---|
| `0` | the command did what it was asked. No row, no difference and an `already stored` snapshot are successes | empty, or warnings | what the command stores, the package of `proposal export`, or the result file of `result attach` |
| `1` | it failed | one line starting with `error:` | no snapshot, no package, no result |
| `2` | the command line could not be read: unknown option, value out of range, missing argument, two options that exclude each other, an `ingest` with nothing to read, or a `proposal status` with no directory | the reason, then usually a pointer to `--help` | nothing |

Seven cases to know:

- When the reader of a pipe stops early, as `head` does, the status is `1` and nothing is printed on
  standard error.
- `target proposal validate` ends with `0` for a valid proposal, complete or not. For one that is
  unreadable or invalid it ends with `1`, and prints its report on standard output all the same:
  its reasons are there, at most 100.
- `target proposal draft` ends with `0` for a refusal too: it is an answer, on standard output, with
  a reason id. In JSON, `data.outcome` tells a `draft` from a `refusal`.
- `target proposal export` ends with `1` for a refusal: no package was written. The line on standard
  error holds a [reason id](cli.md#target-proposal-export). A platform other than `litmus` is a
  command line that cannot be read, `2`.
- `target proposal status` ends with `0` when the directory was read, whatever it holds: a file that
  cannot be read, an incomplete proposal or an origin that changed is in the report. It ends with `1`
  when the directory cannot be read.
- `target result attach` ends with `0` when the result was already there with the same bytes, and with
  `1` for a refusal: nothing was written. The reading of the result does not change the status.
- `target serve` ends with `0` after SIGTERM or SIGINT, and with `1` when it cannot start. A
  refresh that fails does not end it.

A refusal to draft is `0` and a refusal to export or to attach is `1`: the first is the answer of the
command, the others leave out a file that was asked for.

The messages: [Troubleshoot](../how-to/troubleshoot.md). In a script:
[Use the output in scripts](../how-to/use-the-output-in-scripts.md#stop-on-a-failure).
