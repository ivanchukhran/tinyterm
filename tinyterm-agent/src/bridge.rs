//! The GUI-facing trait and the neutral sidebar row IR.
//!
//! `box_model::Element` (an internal wezterm-gui type) must never appear in
//! this crate: the GUI-side adapter (`wezterm-gui/src/tinyterm_bridge.rs`)
//! translates [`SidebarRow`]s into whatever the render pipeline needs.

use anyhow::Result;
use tinyterm_protocol::{DialogRequest, DialogResponse};

/// Status/structure glyph for a sidebar row, semantic only — the GUI adapter
/// picks actual symbols and colors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Workspace,
    Working,
    Blocked,
    Done,
}

/// One row of the 2-level workspace→session sidebar, GUI-agnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidebarRow {
    /// 0 = workspace, 1 = session.
    pub depth: u8,
    pub label: String,
    pub glyph: Glyph,
    /// Optional RGB override; `None` means the adapter's default for the glyph.
    pub color: Option<[u8; 3]>,
    pub selected: bool,
}

/// Operations the agent layer needs from the GUI. Implemented in
/// `wezterm-gui/src/tinyterm_bridge.rs`; every implementation is responsible
/// for marshalling onto the GUI main thread.
///
/// Concurrency invariants (see plan §3):
/// - callers must NOT hold the registry lock across any of these calls;
/// - `show_dialog` blocks until the user answers and must be EPIPE-tolerant
///   on the reply path.
pub trait AgentGuiBridge: Send + Sync {
    /// Spawn a new pane with the given extra env, returning the new pane id.
    fn spawn_pane(
        &self,
        session_id: &str,
        env: &[(String, String)],
        workspace: Option<&str>,
    ) -> Result<u64>;

    /// Focus the window/tab/pane hosting the given session.
    fn activate_session(&self, session_id: &str) -> Result<()>;

    /// Show a Tier-2 native dialog and block until answered or cancelled.
    fn show_dialog(&self, session_id: Option<&str>, req: DialogRequest) -> Result<DialogResponse>;

    /// Request a repaint (sidebar contents changed).
    fn invalidate(&self);
}

/// M0 bridge: logs and declines everything GUI-side. Lets the socket server
/// run before any GUI wiring exists.
pub struct NoopBridge;

impl AgentGuiBridge for NoopBridge {
    fn spawn_pane(
        &self,
        session_id: &str,
        _env: &[(String, String)],
        workspace: Option<&str>,
    ) -> Result<u64> {
        anyhow::bail!("spawn_pane not wired yet (session {session_id}, workspace {workspace:?})")
    }

    fn activate_session(&self, session_id: &str) -> Result<()> {
        anyhow::bail!("activate_session not wired yet (session {session_id})")
    }

    fn show_dialog(
        &self,
        _session_id: Option<&str>,
        _req: DialogRequest,
    ) -> Result<DialogResponse> {
        anyhow::bail!("dialogs not wired yet")
    }

    fn invalidate(&self) {
        log::debug!("NoopBridge::invalidate");
    }
}
