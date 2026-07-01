# tinyterm — Rebase Tracking

tinyterm is a fork of [wezterm](https://github.com/wezterm/wezterm) with a small,
separable agent layer on top. This file is the single source of truth for what we
changed upstream and how to re-apply it across rebases.

## Pinned base

| | |
|---|---|
| **Base commit** | `e46fe38c5a8a2447f9fae8dcd108e7b2484ed8a9` |
| **Base date** | 2026-06-27 |
| **Base subject** | fix: tmux -CC unicode input (#7154) |
| **Remote** | `upstream` → https://github.com/wezterm/wezterm.git |

## Change surface

All agent logic lives in NEW crates / files (no rebase risk):

- `tinyterm-protocol/` — wire-protocol schema (serde types, framing)
- `tinyterm-agent/` — in-process socket server, session registry, `AgentGuiBridge` trait
- `tinyterm-ctl/` — CLI client
- `tinyterm-macos/` — AppKit dialog bridge (macOS only)
- `wezterm-gui/src/tinyterm_bridge.rs` — `AgentGuiBridge` impl + row-IR → box_model adapter (new file)
- `docs/tinyterm/` — tinyterm ADRs + setup/build/run instructions (new folder inside upstream `docs/`)

Upstream **edits** are confined to these touchpoints, each marked with a
`// TINYTERM:` sentinel comment:

| # | File | Purpose | Status |
|---|---|---|---|
| 1 | `Cargo.toml` | workspace members + `objc2-app-kit` workspace dep | **done (M0)** |
| 2 | `wezterm-gui/src/main.rs` | `mod tinyterm_bridge;` + start call (2 lines) | **done (M0)** |
| 2b | `wezterm-gui/Cargo.toml` | `tinyterm-agent` + `tinyterm-macos` deps | **done (M0)** |
| 3 | `wezterm-gui/src/termwindow/resize.rs` | sidebar padding-inset (geometry core) | pending (M1.5) |
| 4 | `wezterm-gui/src/termwindow/render/paint.rs` | paint origin + sidebar draw call | pending (M1.5/M2) |
| 5 | `wezterm-gui/src/termwindow/render/pane.rs`, `render/split.rs` | honor inset in positioning | pending (M1.5) |
| 6 | `wezterm-gui/src/termwindow/mouseevent.rs` | sidebar hit-testing | pending (M2) |
| 7 | `wezterm-gui/src/termwindow/keyevent.rs` | tinyterm keybinding hook | pending (M2) |

## Rebase checklist

1. `git fetch upstream main`
2. `git rebase upstream/main`
3. `grep -rn "// TINYTERM:" --include="*.rs" --include="*.toml" .` — verify every
   touchpoint above survived; re-apply any dropped hunk.
4. `cargo build` — full workspace builds clean.
5. `cargo run --bin tinyterm-ctl -- status working` round-trips against a running
   tinyterm (smoke).
6. Update the **Pinned base** table above to the new base commit.

## Conventions

- Every upstream edit carries `// TINYTERM:` (or `# TINYTERM:` in TOML) on its own
  line — greppable, and a merge-conflict landmark.
- Never edit `mux/`, `codec/`, `wezterm-client/` — we only *call* `mux`/`config`
  public APIs from the new crates.
- `.omc/` (planning artifacts) is excluded via `.git/info/exclude`, not upstream
  `.gitignore`, to keep that file diff-free.
