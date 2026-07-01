# ADR-0002: Own versioned JSON protocol over an in-process unix-socket listener

- **Status:** Accepted
- **Milestone:** M0 (2026-07-01)

## Context

Agents need one channel to (a) report 3-state status (working/blocked/done),
(b) spawn panes, and (c) pop dialogs that return values. Three placements for
the server side were considered:

1. **B1 — in-process listener** in a new `tinyterm-agent` crate, started by one
   hook in `wezterm-gui`.
2. **B2 — extend wezterm's existing mux-server/CLI codec** with new PDUs —
   rejected: editing upstream `codec`/`wezterm-client` is exactly the large,
   churn-prone diff the fork strategy avoids, and it couples our agent contract
   to upstream PDU evolution.
3. **B3 — standalone `tinyterm-agentd` sidecar** — rejected: it still must
   reach into the GUI process for pane spawning and main-thread dialogs, so it
   re-creates all of B1's GUI work plus an IPC hop and a second lifecycle.

## Decision

**B1**, with the wire contract owned by us, not wezterm:

- **`tinyterm-protocol`** is a pure-schema crate (serde only, no wezterm deps):
  requests `Register`, `Status`, `SpawnPane`, `Dialog`; responses including
  structured `DialogResponse`; an envelope carrying `version` (currently 1),
  `request_id` (client-generated, echoed back), and `session_id`.
- **Framing:** 4-byte big-endian length prefix + JSON, 1 MiB frame cap,
  `deny_unknown_fields` on all types.
- **Listener:** `tinyterm_agent::start_server(bridge)` binds
  `~/.local/share/tinyterm/agent.sock` (dir `0700`, socket `0600`,
  overridable via `TINYTERM_SOCKET`), serving on plain background threads —
  one acceptor, one per connection. GUI work crosses the `AgentGuiBridge`
  trait, whose GUI-side implementation owns main-thread marshalling; the
  agent crate never depends on `wezterm-gui`.
- **Session identity:** the registry is keyed by session id (pane/window ids
  are secondary). Protocol-spawned panes get two-phase association: the bridge
  generates the id and injects `TINYTERM_SESSION_ID`/`TINYTERM_SOCKET` into the
  pane's environment at spawn; the session becomes agentic when the process
  inside later sends `Register` with that id.
- **`tinyterm-ctl`** is a thin CLI over the same schema (depends only on
  `tinyterm-protocol`), reading the env vars above.

## Trust model (v1)

The socket is per-user (`0600`), but any process of the same user can connect
and claim any `session_id`. Accepted for a single-user desktop v1; no cross-user
or cross-trust boundary is claimed.

## Consequences

- Upstream protocol churn can never break agents; schema evolution is governed
  by our own `version` field.
- The GUI process gains a listener lifecycle; server failure is non-fatal by
  design (the terminal stays fully usable, errors are logged).
- Verified in M0 by a live round-trip: `tinyterm-ctl register` + `status
  working` against a running tinyterm, logged server-side, plus an in-repo
  socket integration test.
