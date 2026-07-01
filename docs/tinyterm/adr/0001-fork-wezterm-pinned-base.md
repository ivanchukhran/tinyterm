# ADR-0001: Fork wezterm at a pinned base; isolate the agent layer in new crates

- **Status:** Accepted
- **Milestone:** M0 (2026-07-01)

## Context

tinyterm must keep the entire wezterm feature set (GPU terminal, Lua config,
keybindings, multiplexing) while adding an agent layer: a control protocol,
a session sidebar, and native dialogs. Three build strategies were considered
during planning:

1. **Build on wezterm's crates** (termwiz/wezterm-term as libraries) — rebuilds
   config, keybindings, and window management that v1 explicitly defers.
2. **Wrap an existing terminal** from the outside — cannot render custom
   sidebar chrome inside the window or intercept the render loop.
3. **Fork wezterm** — parity, config, and keybindings are inherited rather than
   built; source access enables GPU-pipeline chrome and in-process dialogs.

The cost of a fork is tracking upstream: every edited upstream line is a future
merge-conflict tax.

## Decision

Fork wezterm, pinned at commit `e46fe38c5a8a2447f9fae8dcd108e7b2484ed8a9`
(upstream `main`, 2026-06-27), with `upstream` as a git remote for rebases.

Contain the fork tax structurally:

- **All agent logic lives in new crates** — `tinyterm-protocol`,
  `tinyterm-agent`, `tinyterm-ctl`, `tinyterm-macos` — plus one new GUI-side
  file, `wezterm-gui/src/tinyterm_bridge.rs`. New files carry no rebase risk.
- **Upstream edits are confined to enumerated touchpoints**, each marked with a
  `// TINYTERM:` (or `# TINYTERM:` in TOML) sentinel so `grep` enumerates the
  whole diff surface. The authoritative touchpoint table and re-apply checklist
  live in `REBASE.md`.
- **`mux`, `codec`, and `wezterm-client` are never edited.** The agent layer
  only calls stable public APIs of `mux`/`config`.
- Planning artifacts (`.omc/`) are excluded via `.git/info/exclude` rather than
  editing upstream `.gitignore`.

M0 touchpoints actually paid: root `Cargo.toml` (workspace members + one
workspace dep), `wezterm-gui/Cargo.toml` (two path deps),
`wezterm-gui/src/main.rs` (2 lines: module declaration + one start call).

## Consequences

- Full wezterm parity is inherited for free (verified: pristine upstream build
  passed before any tinyterm code landed).
- Rebasing onto upstream is a first-class recurring chore; `REBASE.md` is the
  contract. A nightly rebase-and-rebuild CI job is planned to surface drift
  early.
- The terminal core stays cross-platform; only the agent layer is macOS-first.
