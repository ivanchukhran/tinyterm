# Build

_Last updated: M0._

All commands run from the repo root. If cargo isn't on your `PATH`, prefix
with `mise exec --` (see [setup](setup.md)).

## Full build

```sh
cargo build
```

Builds the whole workspace: the terminal (`wezterm-gui`, with the tinyterm
agent layer linked in) plus the agent crates. First build takes a few minutes;
incremental rebuilds of the agent crates are seconds.

## The tinyterm crates

| Crate | What it is |
|---|---|
| `tinyterm-protocol` | Wire schema (serde types + framing) — no wezterm deps |
| `tinyterm-agent` | In-process socket server, session registry, `AgentGuiBridge` trait |
| `tinyterm-ctl` | CLI client for the control socket |
| `tinyterm-macos` | AppKit dialog bridge (macOS only) |

Build/test them in isolation for fast iteration:

```sh
cargo test -p tinyterm-protocol -p tinyterm-agent   # schema + registry + live socket tests
cargo build -p tinyterm-ctl
cargo build -p wezterm-gui                          # the terminal itself
```

## AppKit link smoke test

Proves objc2-app-kit links and pops a real native dialog (macOS only):

```sh
cargo run -p tinyterm-macos --example nsalert_smoke
```

## Verifying the upstream-diff budget

The entire upstream edit surface must stay enumerable:

```sh
grep -rn "TINYTERM:" --include="*.rs" --include="*.toml" . \
  | grep -v -e '^./tinyterm-' -e '^./target/'
```

Compare against the touchpoint table in [`REBASE.md`](../../../REBASE.md).
