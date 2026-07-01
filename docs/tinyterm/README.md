# tinyterm documentation

tinyterm is a fork of [wezterm](https://github.com/wezterm/wezterm) that adds an
**agent layer**: a control protocol AI coding agents use to report status and pop
native dialogs, plus a workspace→session sidebar for triaging several agent
sessions at once. Everything else — GPU rendering, panes/tabs, Lua config,
keybindings — is inherited from wezterm unchanged.

This directory is tinyterm-specific; the rest of `docs/` is upstream wezterm
documentation.

## Layout

- [`adr/`](adr/) — Architecture Decision Records. One or more ADRs are added at
  the completion of each milestone, recording only decisions that milestone
  actually settled.
- [`instructions/`](instructions/) — how to [set up](instructions/setup.md),
  [build](instructions/build.md), and [run](instructions/run.md) tinyterm.
  Updated at each milestone when the processes change.

## Milestones

| Milestone | Scope | Status |
|---|---|---|
| M0 | Fork + protocol foundation: pinned base, 4 agent crates, control socket, CLI round-trip, AppKit link proof | **done** (ADR-0001..0003) |
| M1 | Session registry + spawn bridge + live status, surfaced via an overlay fast-switcher | pending |
| M1.5 | Geometry spike: sidebar padding-inset, mouse/selection alignment proof | pending |
| M2 | Persistent 2-level workspace→session sidebar (GPU chrome) | pending |
| M3 | Tier-2 native dialogs (confirm/input/select/file) closing the unblock loop | pending |
| M4 | Claude Code hook integration, persistence scoping, rebase hygiene | pending |

Rebase discipline (pinned base commit, upstream-edit touchpoint table, re-apply
checklist) lives in [`REBASE.md`](../../REBASE.md) at the repo root.
