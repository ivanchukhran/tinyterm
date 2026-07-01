//! The session registry: the single source of truth for agentic sessions.
//!
//! Keyed by `SessionId`; `PaneId`/`WindowId` are secondary indices (wezterm
//! pane ids are globally monotonic and never reused, so there is no ABA
//! hazard on the secondary index).
//!
//! Locking invariant: never hold the internal lock across a marshal or
//! `.await`. All public methods take the lock, mutate/copy, and drop it
//! before returning.

use crate::bridge::{Glyph, SidebarRow};
use std::collections::HashMap;
use std::sync::RwLock;
use std::time::Instant;
use tinyterm_protocol::Status;

pub type SessionId = String;

#[derive(Debug, Clone)]
pub struct SessionEntry {
    pub session_id: SessionId,
    pub workspace: Option<String>,
    pub status: Status,
    /// Pane hosting this session, once associated (two-phase: recorded as
    /// pending at spawn, joined on `Register`).
    pub pane_id: Option<u64>,
    /// True once the session has sent `Register` (opted in as agentic).
    pub registered: bool,
    pub last_update: Instant,
}

#[derive(Default)]
pub struct Registry {
    inner: RwLock<HashMap<SessionId, SessionEntry>>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Phase 1 of the association: a protocol-initiated spawn records the
    /// generated session id and (once known) its pane id, pre-registration.
    pub fn record_spawn(&self, session_id: &str, workspace: Option<&str>, pane_id: u64) {
        let mut map = self.inner.write().unwrap();
        let entry = map
            .entry(session_id.to_string())
            .or_insert_with(|| SessionEntry {
                session_id: session_id.to_string(),
                workspace: workspace.map(str::to_string),
                status: Status::Working,
                pane_id: None,
                registered: false,
                last_update: Instant::now(),
            });
        entry.pane_id = Some(pane_id);
        entry.last_update = Instant::now();
    }

    /// Phase 2: the agent inside the pane opts in. Joins any pending spawn
    /// record; a self-registering session with no prior spawn record is
    /// created fresh (pane association stays `None` — deferred past v1).
    pub fn register(&self, session_id: &str, workspace: Option<&str>) {
        let mut map = self.inner.write().unwrap();
        let entry = map
            .entry(session_id.to_string())
            .or_insert_with(|| SessionEntry {
                session_id: session_id.to_string(),
                workspace: None,
                status: Status::Working,
                pane_id: None,
                registered: false,
                last_update: Instant::now(),
            });
        if workspace.is_some() {
            entry.workspace = workspace.map(str::to_string);
        }
        entry.registered = true;
        entry.last_update = Instant::now();
    }

    /// Returns false if the session is unknown.
    pub fn set_status(&self, session_id: &str, status: Status) -> bool {
        let mut map = self.inner.write().unwrap();
        match map.get_mut(session_id) {
            Some(entry) => {
                entry.status = status;
                entry.last_update = Instant::now();
                true
            }
            None => false,
        }
    }

    /// Session's pane disappeared (`PaneRemoved`): drop the session.
    pub fn remove_by_pane(&self, pane_id: u64) -> Option<SessionEntry> {
        let mut map = self.inner.write().unwrap();
        let key = map
            .values()
            .find(|e| e.pane_id == Some(pane_id))
            .map(|e| e.session_id.clone())?;
        map.remove(&key)
    }

    pub fn get(&self, session_id: &str) -> Option<SessionEntry> {
        self.inner.read().unwrap().get(session_id).cloned()
    }

    pub fn len(&self) -> usize {
        self.inner.read().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.inner.read().unwrap().is_empty()
    }

    /// Snapshot the registry as the neutral 2-level row IR: workspaces
    /// (level 0) with their registered sessions nested (level 1), both sorted
    /// for stable rendering.
    pub fn render_rows(&self) -> Vec<SidebarRow> {
        let map = self.inner.read().unwrap();
        let mut by_workspace: HashMap<&str, Vec<&SessionEntry>> = HashMap::new();
        for entry in map.values().filter(|e| e.registered) {
            by_workspace
                .entry(entry.workspace.as_deref().unwrap_or("default"))
                .or_default()
                .push(entry);
        }
        let mut workspaces: Vec<_> = by_workspace.into_iter().collect();
        workspaces.sort_by(|a, b| a.0.cmp(b.0));

        let mut rows = Vec::new();
        for (workspace, mut sessions) in workspaces {
            rows.push(SidebarRow {
                depth: 0,
                label: workspace.to_string(),
                glyph: Glyph::Workspace,
                color: None,
                selected: false,
            });
            sessions.sort_by(|a, b| a.session_id.cmp(&b.session_id));
            for session in sessions {
                rows.push(SidebarRow {
                    depth: 1,
                    label: session.session_id.clone(),
                    glyph: match session.status {
                        Status::Working => Glyph::Working,
                        Status::Blocked => Glyph::Blocked,
                        Status::Done => Glyph::Done,
                    },
                    color: None,
                    selected: false,
                });
            }
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_phase_association_joins_on_register() {
        let reg = Registry::new();
        reg.record_spawn("sess-1", Some("alpha"), 7);
        // not yet agentic
        assert!(reg.render_rows().is_empty());

        reg.register("sess-1", None);
        let entry = reg.get("sess-1").unwrap();
        assert_eq!(entry.pane_id, Some(7));
        assert_eq!(entry.workspace.as_deref(), Some("alpha"));
        assert!(entry.registered);

        let rows = reg.render_rows();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].depth, 0);
        assert_eq!(rows[0].label, "alpha");
        assert_eq!(rows[1].depth, 1);
        assert_eq!(rows[1].glyph, Glyph::Working);
    }

    #[test]
    fn status_updates_flow_to_rows() {
        let reg = Registry::new();
        reg.register("sess-2", Some("beta"));
        assert!(reg.set_status("sess-2", Status::Blocked));
        let rows = reg.render_rows();
        assert_eq!(rows[1].glyph, Glyph::Blocked);
        assert!(!reg.set_status("nope", Status::Done));
    }

    #[test]
    fn remove_by_pane_drops_session() {
        let reg = Registry::new();
        reg.record_spawn("sess-3", Some("gamma"), 11);
        reg.register("sess-3", None);
        assert_eq!(reg.remove_by_pane(11).unwrap().session_id, "sess-3");
        assert!(reg.is_empty());
    }
}
