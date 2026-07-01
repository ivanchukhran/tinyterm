//! In-process agent-control server for tinyterm.
//!
//! Hosts the unix-socket listener, the session registry, and the
//! [`AgentGuiBridge`] trait that inverts the dependency on the GUI: this crate
//! never depends on `wezterm-gui`; the GUI implements the bridge and hands it
//! to [`start_server`].

pub mod bridge;
pub mod registry;
pub mod server;

/// Re-export so GUI-side code doesn't need its own tinyterm-protocol dep.
pub use tinyterm_protocol as protocol;

pub use bridge::{AgentGuiBridge, Glyph, NoopBridge, SidebarRow};
pub use registry::{Registry, SessionEntry, SessionId};
pub use server::{default_socket_path, start_server, ServerHandle};
