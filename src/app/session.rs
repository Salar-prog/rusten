//! Session persistence (plan §Phase 4): save/restore open tabs, workspaces,
//! active tab/workspace, and per-tab navigation history next to `config.toml`.
//!
//! The file is the browser's own memory across restarts: on startup
//! `AppState::init` restores every tab as *suspended* (zero WebView cost
//! until clicked), re-applies Essentials, and revives the saved active tab.
//! Like `Config`, a missing or malformed session never blocks startup — it
//! just means "start fresh".

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::app::config::Config;
use crate::app::state::{AppState, TabHistory};
use crate::tab::{TabId, Workspace, WorkspaceId};

/// On-disk session shape. Every field has a default, so a partial file
/// (or one written by an older build) still round-trips.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub workspaces: Vec<Workspace>,
    pub active_workspace: Option<WorkspaceId>,
    pub tabs: Vec<SessionTab>,
    pub active_tab: Option<TabId>,
}

/// One saved tab. `essential` and `history` live here rather than inside
/// `Tab` because `Tab` holds an `Instant` and is not serializable.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionTab {
    pub id: TabId,
    pub url: String,
    pub title: String,
    pub workspace_id: WorkspaceId,
    pub essential: bool,
    pub history: TabHistory,
}

impl Default for SessionTab {
    fn default() -> Self {
        Self {
            id: TabId::new_v4(),
            url: String::new(),
            title: String::new(),
            workspace_id: WorkspaceId::nil(),
            essential: false,
            history: TabHistory::default(),
        }
    }
}

impl Session {
    /// `<config dir>/zen-rust-browser/session.toml` — the directory that
    /// holds `config.toml` (i.e. `Config::save_path().parent()`).
    pub fn save_path() -> PathBuf {
        Config::save_path()
            .parent()
            .map(|d| d.join("session.toml"))
            .unwrap_or_else(|| PathBuf::from("session.toml"))
    }

    /// Never fails: no file / unreadable / malformed → `None` (start fresh).
    pub fn load() -> Option<Session> {
        let path = Self::save_path();
        let text = std::fs::read_to_string(&path).ok()?;
        match toml::from_str::<Session>(&text) {
            Ok(session) => Some(session),
            Err(e) => {
                eprintln!("session: ignoring {} ({e})", path.display());
                None
            }
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::save_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, toml::to_string_pretty(self)?)?;
        Ok(())
    }

    /// Snapshot the live app state into a savable session.
    pub fn capture(state: &AppState) -> Self {
        Self {
            workspaces: state.workspaces.all().to_vec(),
            active_workspace: Some(state.workspaces.active()),
            tabs: state
                .tabs
                .tabs()
                .iter()
                .map(|t| SessionTab {
                    id: t.id,
                    url: t.url.clone(),
                    title: t.title.clone(),
                    workspace_id: t.workspace_id,
                    essential: t.is_essential(),
                    history: state.history.get(&t.id).cloned().unwrap_or_default(),
                })
                .collect(),
            active_tab: state.tabs.active_id(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_roundtrips_through_toml() {
        let s = Session::default();
        let text = toml::to_string(&s).expect("serialize");
        let back: Session = toml::from_str(&text).expect("parse");
        assert!(back.tabs.is_empty());
        assert!(back.active_tab.is_none());
    }

    #[test]
    fn partial_toml_fills_missing_fields_with_defaults() {
        let s: Session = toml::from_str(
            "[[tabs]]\nid = \"00000000-0000-0000-0000-000000000001\"\nurl = \"https://x.example/\"\n",
        )
        .expect("parse");
        assert_eq!(s.tabs.len(), 1);
        assert_eq!(s.tabs[0].url, "https://x.example/");
        assert!(!s.tabs[0].essential);
        assert!(s.tabs[0].history.entries.is_empty());
        assert!(s.active_tab.is_none());
    }
}
