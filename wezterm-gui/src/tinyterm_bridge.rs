//! TINYTERM: GUI-side home of the agent layer.
//!
//! This file is NEW (not an upstream edit): it owns the control-socket
//! server handle and, from M1 on, the real `AgentGuiBridge` implementation
//! plus the row-IR → box_model adapter for the sidebar. Keeping all of that
//! here keeps the diff in upstream files down to sentinel-marked one-liners.

use std::sync::{Arc, OnceLock};
use tinyterm_agent::{NoopBridge, ServerHandle};

static AGENT: OnceLock<ServerHandle> = OnceLock::new();

/// Start the agent control-socket server. Called once from `main.rs` after
/// the GUI frontend exists. M0 wires the no-op bridge; the real GUI bridge
/// replaces it in M1.
pub fn start() {
    match tinyterm_agent::start_server(Arc::new(NoopBridge)) {
        Ok(handle) => {
            log::info!(
                "tinyterm agent control socket ready at {}",
                handle.socket_path.display()
            );
            if AGENT.set(handle).is_err() {
                log::error!("tinyterm agent server started twice; ignoring second start");
            }
        }
        Err(err) => {
            // The terminal must stay fully usable without the agent layer.
            log::error!("tinyterm agent server failed to start: {err:#}");
        }
    }
}

/// The running server handle (registry + socket path), if the server started.
#[allow(dead_code)] // consumed from M1 (overlay/sidebar render_rows)
pub fn agent() -> Option<&'static ServerHandle> {
    AGENT.get()
}

/// Tier-2 dialog backend. Wired into the real bridge in M3; referenced here
/// so tinyterm-macos is linked into this binary from M0 (link smoke test).
#[cfg(target_os = "macos")]
#[allow(dead_code)]
pub fn dialog_backend(
    req: tinyterm_agent::protocol::DialogRequest,
) -> anyhow::Result<tinyterm_agent::protocol::DialogResponse> {
    tinyterm_macos::show_dialog(req)
}
