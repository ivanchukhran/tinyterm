# Setup

One-time environment preparation for developing tinyterm.

_Last updated: M0._

## Prerequisites

- **macOS** (the terminal core is cross-platform, but the agent layer —
  dialogs, and later the sidebar keybindings — is macOS-first in v1).
- **Xcode Command Line Tools** — `xcode-select --install` if
  `xcode-select -p` prints nothing.
- **[mise](https://mise.jdx.dev)** — manages the Rust toolchain for this repo.

## Toolchain

The repo pins Rust via `mise.toml` (currently Rust 1.96). From the repo root:

```sh
mise install
```

In shells where mise shims aren't on `PATH` (scripts, CI, non-interactive
shells), prefix cargo commands with `mise exec --`:

```sh
mise exec -- cargo --version
```

## Repository

The repo is a fork of wezterm with the `upstream` remote pointing at
`https://github.com/wezterm/wezterm.git`, pinned at the base commit recorded in
[`REBASE.md`](../../../REBASE.md). If you cloned from somewhere that lacks the
remote:

```sh
git remote add upstream https://github.com/wezterm/wezterm.git
```

Do not rebase casually — follow the checklist in `REBASE.md`, which also
enumerates every file we edit upstream (all marked with `// TINYTERM:`
sentinels).
