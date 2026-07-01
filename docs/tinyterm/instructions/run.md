# Run

_Last updated: M0._

## Launch the terminal

```sh
./target/debug/wezterm-gui start
```

This is stock wezterm behavior plus the agent layer: on startup tinyterm binds
the agent control socket at `~/.local/share/tinyterm/agent.sock` (override
with `TINYTERM_SOCKET`). The terminal is fully usable even if the socket
fails to bind — the agent layer degrades to logging an error, never blocks
the terminal.

To see agent-layer logs, run with:

```sh
WEZTERM_LOG=info ./target/debug/wezterm-gui start
```

Look for:

```
tinyterm_agent::server > tinyterm-agent listening on /Users/you/.local/share/tinyterm/agent.sock
```

Only one tinyterm instance can own the socket; a second instance logs an error
and runs without the agent layer.

## Talk to it with tinyterm-ctl

From any shell while tinyterm is running:

```sh
export TINYTERM_SESSION_ID=my-session   # normally injected by tinyterm at spawn (M1+)

./target/debug/tinyterm-ctl register --workspace alpha
./target/debug/tinyterm-ctl status working
./target/debug/tinyterm-ctl status blocked
./target/debug/tinyterm-ctl status done
```

Each command prints the server's JSON response, e.g.:

```json
{
  "type": "registered",
  "session_id": "my-session"
}
```

`tinyterm-ctl` resolves the socket from `--socket`, then `$TINYTERM_SOCKET`,
then the default path. The session id comes from `--session-id` or
`$TINYTERM_SESSION_ID`.

## What works at which milestone

| Command | Since |
|---|---|
| `register`, `status` | M0 |
| `spawn-pane` | M1 (returns an "not wired yet" error before that) |
| `dialog confirm/input/select/file` | M3 (same) |

Session state is ephemeral by design: restarting tinyterm empties the
registry; sessions reappear when their agents re-`register`.
