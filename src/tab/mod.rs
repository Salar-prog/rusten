//! Tab data model: lifecycle state machine, manager, workspaces.

pub mod manager;
pub mod state;
pub mod workspace;

pub use manager::{Activation, TabManager};
pub use state::{Snapshot, Tab, TabKind, TabState};
pub use workspace::{Workspace, WorkspaceId, WorkspaceManager};

/// Stable identifier for a tab across suspend/resume.
pub type TabId = uuid::Uuid;
