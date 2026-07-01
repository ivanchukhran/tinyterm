# ADR-0003: AppKit dialogs via objc2 / objc2-app-kit

- **Status:** Accepted
- **Milestone:** M0 (2026-07-01)

## Context

Tier-2 native dialogs (confirm/input/select/file) need an AppKit binding from
Rust. wezterm's `window` crate historically uses the legacy `objc 0.2` +
`cocoa 0.25` crates; the modern alternative is the `objc2` family. Mixing
objc-runtime binding generations in one binary is a known source of
linker/symbol conflicts, so the choice had to be validated at build time
before any dialog work (a wrong choice discovered at M3 would be expensive).

## Decision

Use **`objc2 0.6` + `objc2-app-kit 0.3` + `objc2-foundation 0.3`** in the new
`tinyterm-macos` crate.

Deciding factor: the wezterm workspace **already ships both generations** —
`objc`/`cocoa` alongside `objc2`, `objc2-foundation`, and
`objc2-user-notifications` — so coexistence was already proven upstream. Only
`objc2-app-kit` needed adding as a workspace dependency, staying in the same
generation as the objc2 crates already present.

Structure:

- `tinyterm-macos` is `#[cfg(target_os = "macos")]`-gated with a stub that
  returns an "unsupported platform" error elsewhere.
- Dialogs run via `NSAlert`-family `runModal` on the GUI main thread, enforced
  at runtime with `MainThreadMarker`.
- M0 implements `Confirm` end-to-end; input/select/file land in M3.

## Link proof (M0 exit)

Two levels were verified:

1. `cargo build -p tinyterm-macos --example nsalert_smoke` — a runnable binary
   popping a real NSAlert.
2. The stronger form: `wezterm-gui` itself now depends on `tinyterm-macos`
   (referenced from `tinyterm_bridge.rs`), so the shipping binary links
   `objc`, `cocoa`, `objc2`, and `objc2-app-kit` together. It builds and runs
   cleanly.

## Consequences

- No linker gamble left for M3; dialog work is purely additive.
- `runModal` blocks the GUI main thread for the dialog's lifetime (nested modal
  runloop): while a dialog is open, glyph updates and keyboard-jump stall.
  Accepted for v1's single-operator flow; non-blocking sheets/async completion
  handlers are the v1.1 upgrade path.
- AppKit objects are not `Send`: they must be created and consumed entirely
  inside a single main-thread closure/future — an invariant the M3 bridge
  implementation must hold.
