---
title: Install shell completion
description: Install the completion script of target for bash, zsh or fish, or load it for the current shell only.
audience: users
status: active
updated: 2026-12-30
---

# Install shell completion

Shell completion is generated from the command line itself, so it matches the installed
version. It completes every command, every option and the listed values.
`target completions --help` gives the install path for each shell.

## Install it

```sh
target completions bash > ~/.local/share/bash-completion/completions/target
target completions zsh > "${fpath[1]}/_target"
target completions fish > ~/.config/fish/completions/target.fish
```

Bash needs the bash-completion package. For zsh, start a new shell afterwards.

## Or load it for the current shell only

```sh
source <(target completions bash)
source <(target completions zsh)
target completions fish | source
```

After an upgrade of `target`, write the script again.
