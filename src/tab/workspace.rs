//! Workspaces (Zen feature): logical tab groups like "Work" / "Personal".

use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub type WorkspaceId = Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Workspace {
    pub id: WorkspaceId,
    pub name: String,
    /// Single-character Zen-style container badge (first letter of the name).
    pub container: char,
}

impl Workspace {
    pub fn new(name: impl Into<String>) -> Self {
        let name = name.into();
        let container = name
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .next()
            .unwrap_or('?');
        Self {
            id: Uuid::new_v4(),
            name,
            container,
        }
    }
}

#[derive(Debug, Clone)]
pub struct WorkspaceManager {
    workspaces: Vec<Workspace>,
    active: WorkspaceId,
}

impl Default for WorkspaceManager {
    fn default() -> Self {
        Self::with_default()
    }
}

impl WorkspaceManager {
    /// Restore constructor (session persistence): adopt the saved
    /// workspaces and active id. An empty vec falls back to the default
    /// "Personal" workspace; an unknown active id clamps to the first.
    pub fn from_session(workspaces: Vec<Workspace>, active: Option<WorkspaceId>) -> Self {
        if workspaces.is_empty() {
            return Self::with_default();
        }
        let fallback = workspaces[0].id;
        let active = active
            .filter(|id| workspaces.iter().any(|w| w.id == *id))
            .unwrap_or(fallback);
        Self { workspaces, active }
    }

    pub fn with_default() -> Self {
        let ws = Workspace::new("Personal");
        let id = ws.id;
        Self {
            workspaces: vec![ws],
            active: id,
        }
    }

    pub fn all(&self) -> &[Workspace] {
        &self.workspaces
    }

    pub fn count(&self) -> usize {
        self.workspaces.len()
    }

    pub fn get(&self, id: WorkspaceId) -> Option<&Workspace> {
        self.workspaces.iter().find(|w| w.id == id)
    }

    pub fn active(&self) -> WorkspaceId {
        self.active
    }

    pub fn active_workspace(&self) -> &Workspace {
        // The list can never be empty (see `remove`).
        self.workspaces
            .iter()
            .find(|w| w.id == self.active)
            .unwrap_or(&self.workspaces[0])
    }

    pub fn create(&mut self, name: impl Into<String>) -> WorkspaceId {
        let ws = Workspace::new(name);
        let id = ws.id;
        self.workspaces.push(ws);
        id
    }

    /// Returns false if `id` is not a known workspace.
    pub fn switch(&mut self, id: WorkspaceId) -> bool {
        if self.workspaces.iter().any(|w| w.id == id) {
            self.active = id;
            true
        } else {
            false
        }
    }

    pub fn rename(&mut self, id: WorkspaceId, name: impl Into<String>) {
        if let Some(ws) = self.workspaces.iter_mut().find(|w| w.id == id) {
            ws.name = name.into();
            ws.container = ws
                .name
                .chars()
                .next()
                .unwrap_or('?')
                .to_uppercase()
                .next()
                .unwrap_or('?');
        }
    }

    /// Never allow removing the last remaining workspace.
    pub fn remove(&mut self, id: WorkspaceId) -> bool {
        if self.workspaces.len() <= 1 {
            return false;
        }
        let before = self.workspaces.len();
        self.workspaces.retain(|w| w.id != id);
        if self.workspaces.len() == before {
            return false;
        }
        if self.active == id {
            self.active = self.workspaces[0].id;
        }
        true
    }
}
