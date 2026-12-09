//! Tab lifecycle state machine (plan §Key Implementation Mechanics #1).
//!
//! The defining property of this browser lives here: a `Suspended` tab has NO
//! live rendering surface — the native WebView instance is destroyed and only
//! cheap metadata (url/title/scroll/screenshot) survives. Hidden WebViews
//! still retain memory; only destroying them actually frees RAM.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::tab::TabId;

/// Zen tab kind. Essentials are pinned app-tabs (Gmail, calendar…) and are
/// the one class the suspension engine must *never* put to sleep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabKind {
    Normal,
    Essential,
}

/// Lifecycle of a tab's rendering surface. The cost difference between these
/// two variants is the entire point of the browser.
#[derive(Debug, Clone)]
pub enum TabState {
    /// WebView alive: holds a native surface and counts against RAM/CPU.
    Live { last_active: Instant },
    /// WebView destroyed: only this cheap metadata survives (0% CPU, <5 MB).
    Suspended(Snapshot),
}

/// Everything we remember about a page while its WebView is destroyed.
/// Restoring a tab re-creates a fresh WebView from this snapshot.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Snapshot {
    /// (x, y) scroll offset to re-apply after restore.
    pub scroll: (f64, f64),
    /// Cached screenshot shown in the Glance overlay while suspended.
    pub screenshot_preview: Option<Vec<u8>>,
    /// Unix seconds when the tab was suspended (for "suspended 12m ago").
    pub suspended_at_unix: i64,
}

impl Snapshot {
    pub fn new() -> Self {
        Self {
            scroll: (0.0, 0.0),
            screenshot_preview: None,
            suspended_at_unix: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0),
        }
    }

    /// Whole seconds this tab has been asleep.
    pub fn asleep_for_secs(&self) -> i64 {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        (now - self.suspended_at_unix).max(0)
    }
}

/// A single browser tab. `url`/`title`/`favicon` always survive suspension;
/// the state enum holds what only one of the two modes can have.
#[derive(Debug, Clone)]
pub struct Tab {
    pub id: TabId,
    pub kind: TabKind,
    pub workspace_id: uuid::Uuid,
    pub url: String,
    pub title: String,
    pub favicon: Option<Vec<u8>>,
    pub state: TabState,
}

impl Tab {
    /// Open a brand-new tab that is immediately Live at `url`.
    pub fn new_live(url: impl Into<String>, workspace_id: uuid::Uuid) -> Self {
        Self {
            id: TabId::new_v4(),
            kind: TabKind::Normal,
            workspace_id,
            url: url.into(),
            title: String::new(),
            favicon: None,
            state: TabState::live(),
        }
    }

    /// Re-create a tab as Suspended (session restore path): the user sees it
    /// in the sidebar instantly, but no WebView exists until they click it.
    pub fn suspended(url: impl Into<String>, title: impl Into<String>, workspace_id: uuid::Uuid) -> Self {
        Self {
            id: TabId::new_v4(),
            kind: TabKind::Normal,
            workspace_id,
            url: url.into(),
            title: title.into(),
            favicon: None,
            state: TabState::Suspended(Snapshot::new()),
        }
    }

    /// A tab is Essential (Zen "pinned apps") only if the user pinned it;
    /// restored sessions re-apply this.
    pub fn set_essential(&mut self, essential: bool) {
        self.kind = if essential {
            TabKind::Essential
        } else {
            TabKind::Normal
        };
    }

    pub fn is_essential(&self) -> bool {
        matches!(self.kind, TabKind::Essential)
    }

    pub fn is_live(&self) -> bool {
        matches!(self.state, TabState::Live { .. })
    }

    /// Mark the tab as interacted-with now (resets the idle countdown).
    pub fn touch(&mut self) {
        if let TabState::Live { last_active } = &mut self.state {
            *last_active = Instant::now();
        }
    }

    /// Seconds since this tab last had user interaction. Suspended tabs
    /// report `u64::MAX` so any "oldest first" policy orders them last.
    pub fn idle_secs(&self) -> u64 {
        match &self.state {
            TabState::Live { last_active } => last_active.elapsed().as_secs(),
            TabState::Suspended(_) => u64::MAX,
        }
    }

    /// DESTROY the WebView surface (via `WebBackend::close`) and freeze a
    /// snapshot. Returns false if the tab was already suspended.
    pub fn suspend(&mut self) -> bool {
        if !self.is_live() {
            return false;
        }
        self.state = TabState::Suspended(Snapshot::new());
        true
    }

    /// Re-create the WebView surface from the snapshot. Returns the url the
    /// backend must load, or None if the tab was already live.
    pub fn resume(&mut self) -> Option<String> {
        if self.is_live() {
            return None;
        }
        self.state = TabState::live();
        Some(self.url.clone())
    }

    /// Title with a url fallback, for the sidebar and Glance card.
    pub fn display_title(&self) -> String {
        if self.title.trim().is_empty() {
            self.url.clone()
        } else {
            self.title.clone()
        }
    }

    /// Attach a captured screenshot (PNG bytes) to the live snapshot.
    /// Only takes effect when the tab is currently suspended.
    pub fn attach_screenshot(&mut self, shot: Option<Vec<u8>>) {
        if let TabState::Suspended(snap) = &mut self.state {
            snap.screenshot_preview = shot;
        }
    }
}

impl TabState {
    pub fn live() -> Self {
        TabState::Live {
            last_active: Instant::now(),
        }
    }

    pub fn is_live(&self) -> bool {
        matches!(self, TabState::Live { .. })
    }
}

impl TabKind {
    pub fn label(&self) -> &'static str {
        match self {
            TabKind::Normal => "tab",
            TabKind::Essential => "essential",
        }
    }
}
