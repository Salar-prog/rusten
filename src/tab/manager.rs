//! Tab lifecycle orchestrator: open/close/activate plus the enforcement of
//! the suspension policy (plan §Key Implementation Mechanics #3, adapted so
//! the *active* tab and *Essentials* are never auto-suspended — suspending
//! the tab the user is looking at would blank their screen).

use crate::suspension::policy::{SuspendOutcome, SuspendReason, SuspensionPolicy};
use crate::tab::state::Tab;
use crate::tab::workspace::WorkspaceId;
use crate::tab::TabId;

/// Result of activating a tab, so the caller knows whether a WebView load is
/// needed (restored from suspension) or not.
#[derive(Debug, Clone)]
pub enum Activation {
    /// No such tab id.
    Unknown,
    /// Was already live; nothing to load.
    AlreadyLive,
    /// Was suspended; its WebView was just re-created — load `url`.
    Restored { url: String },
}

pub struct TabManager {
    tabs: Vec<Tab>,
    active: Option<TabId>,
}

impl Default for TabManager {
    fn default() -> Self {
        Self::new()
    }
}

impl TabManager {
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            active: None,
        }
    }

    /// Open a fresh, immediately-live tab.
    pub fn open(&mut self, url: impl Into<String>, workspace_id: WorkspaceId) -> TabId {
        let tab = Tab::new_live(url, workspace_id);
        let id = tab.id;
        self.tabs.push(tab);
        self.active = Some(id);
        id
    }

    /// Re-register a tab as Suspended (session restore: instant sidebar,
    /// zero WebView cost until clicked).
    pub fn open_suspended(
        &mut self,
        url: impl Into<String>,
        title: impl Into<String>,
        workspace_id: WorkspaceId,
    ) -> TabId {
        let tab = Tab::suspended(url, title, workspace_id);
        let id = tab.id;
        self.tabs.push(tab);
        id
    }

    /// Like `open_suspended`, but keeps the caller-supplied id (session
    /// restore: persisting ids keeps per-tab history keys valid across
    /// save/load cycles).
    pub fn insert_suspended(
        &mut self,
        id: TabId,
        url: impl Into<String>,
        title: impl Into<String>,
        workspace_id: WorkspaceId,
    ) -> TabId {
        let mut tab = Tab::suspended(url, title, workspace_id);
        tab.id = id;
        self.tabs.push(tab);
        id
    }

    pub fn close(&mut self, id: TabId) -> bool {
        let before = self.tabs.len();
        self.tabs.retain(|t| t.id != id);
        if self.tabs.len() == before {
            return false;
        }
        if self.active == Some(id) {
            // Fall back to the last remaining tab, if any.
            self.active = self.tabs.last().map(|t| t.id);
        }
        true
    }

    /// Make `id` the active tab: touches it and, if it was suspended,
    /// flips it Live (caller must `WebBackend::load` the returned url).
    pub fn activate(&mut self, id: TabId) -> Activation {
        let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) else {
            return Activation::Unknown;
        };
        self.active = Some(id);
        tab.touch();
        match tab.resume() {
            Some(url) => Activation::Restored { url },
            None => Activation::AlreadyLive,
        }
    }

    /// Manually suspend a tab (the sidebar's ⏸ button).
    pub fn suspend(&mut self, id: TabId) -> Option<SuspendOutcome> {
        let tab = self.tabs.iter_mut().find(|t| t.id == id)?;
        if tab.suspend() {
            Some(SuspendOutcome {
                tab_id: id,
                reason: SuspendReason::Manual,
            })
        } else {
            None
        }
    }

    pub fn touch(&mut self, id: TabId) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
            tab.touch();
        }
    }

    /// User interacted with the page (typing in the address bar, reloading,
    /// submitting) — reset the active tab's idle countdown.
    pub fn touch_active(&mut self) {
        if let Some(id) = self.active {
            self.touch(id);
        }
    }

    pub fn set_title(&mut self, id: TabId, title: impl Into<String>) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
            tab.title = title.into();
        }
    }

    pub fn set_url(&mut self, id: TabId, url: impl Into<String>) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
            tab.url = url.into();
            tab.title.clear(); // stale until the next page-title event
        }
    }

    pub fn set_essential(&mut self, id: TabId, essential: bool) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
            tab.set_essential(essential);
        }
    }

    /// Store a captured screenshot into the suspended tab's snapshot.
    /// No-op if the tab isn't suspended (live tabs have no snapshot).
    pub fn attach_screenshot(&mut self, id: TabId, shot: Option<Vec<u8>>) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
            tab.attach_screenshot(shot);
        }
    }

    pub fn active_id(&self) -> Option<TabId> {
        self.active
    }

    pub fn active(&self) -> Option<&Tab> {
        self.tabs.iter().find(|t| Some(t.id) == self.active)
    }

    pub fn tab(&self, id: TabId) -> Option<&Tab> {
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn tabs(&self) -> &[Tab] {
        &self.tabs
    }

    pub fn tabs_in(&self, workspace_id: WorkspaceId) -> Vec<&Tab> {
        self.tabs.iter().filter(|t| t.workspace_id == workspace_id).collect()
    }

    pub fn count(&self) -> usize {
        self.tabs.len()
    }

    pub fn live_count(&self) -> usize {
        self.tabs.iter().filter(|t| t.is_live()).count()
    }

    /// The product-defining rule: suspend background tabs so total cost
    /// tracks "a few open tabs" no matter how many are open.
    ///
    /// Suspension candidates (live tabs) are everything EXCEPT:
    /// - the active tab,
    /// - Essentials (`TabKind::Essential`, Zen's explicit exemption),
    /// - `protected` tabs (Split View panes — the user is viewing them).
    ///
    /// Candidates are processed oldest-interaction first; a candidate is
    /// suspended if any trigger fires:
    /// 1. idle beyond `inactivity_timeout_secs`,
    /// 2. more live tabs than `max_live_tabs`,
    /// 3. system RAM above `memory_threshold_percent` (then all candidates go).
    pub fn enforce_suspension_policy(
        &mut self,
        system_ram_used_pct: f32,
        policy: &SuspensionPolicy,
        protected: &[TabId],
    ) -> Vec<SuspendOutcome> {
        let mut candidates: Vec<(TabId, u64)> = self
            .tabs
            .iter()
            .filter(|t| t.is_live() && !t.is_essential())
            .filter(|t| Some(t.id) != self.active && !protected.contains(&t.id))
            .map(|t| (t.id, t.idle_secs()))
            .collect();
        // Least-recently-used first.
        candidates.sort_by_key(|(_, idle)| *idle);
        candidates.reverse();

        let mut live = self.live_count();
        let mut chosen: Vec<(TabId, SuspendReason)> = Vec::new();

        for (id, idle) in &candidates {
            // Single source of truth for trigger priority (MemoryPressure >
            // TabLimit > Timeout) lives in SuspensionPolicy::suspend_reason.
            let Some(reason) = policy.suspend_reason(*idle, live, system_ram_used_pct) else {
                continue;
            };
            chosen.push((*id, reason));
            live = live.saturating_sub(1);
        }

        let mut outcomes = Vec::new();
        for (id, reason) in chosen {
            if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                if tab.suspend() {
                    outcomes.push(SuspendOutcome { tab_id: id, reason });
                }
            }
        }
        outcomes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tab::TabKind;

    fn ws() -> WorkspaceId {
        WorkspaceId::new_v4()
    }

    #[test]
    fn essentials_are_never_auto_suspended() {
        let w = ws();
        let mut m = TabManager::new();
        let a = m.open("https://a.example", w);
        let e = m.open("https://e.example", w);
        m.set_essential(e, true);
        m.activate(a); // a is active, e is a live background Essential

        let policy = SuspensionPolicy {
            inactivity_timeout_secs: 0, // everything idle "expires" immediately
            max_live_tabs: 0,
            memory_threshold_percent: 100.0,
        };
        let outcomes = m.enforce_suspension_policy(1.0, &policy, &[]);

        // `a` is active and `e` is Essential: both exempt, nothing suspends.
        assert!(outcomes.is_empty(), "Essentials and the active tab are exempt");
        assert!(m.tab(e).unwrap().is_live());
        assert!(m.tab(a).unwrap().is_live());
    }

    #[test]
    fn active_tab_survives_and_suspended_tabs_cost_nothing() {
        let w = ws();
        let mut m = TabManager::new();
        let a = m.open("https://a.example", w);
        let b = m.open("https://b.example", w);
        m.activate(a); // a is active

        let policy = SuspensionPolicy {
            inactivity_timeout_secs: 0,
            max_live_tabs: 0,
            memory_threshold_percent: 100.0,
        };
        let outcomes = m.enforce_suspension_policy(1.0, &policy, &[]);
        assert_eq!(outcomes.len(), 1);
        assert_eq!(outcomes[0].tab_id, b);
        assert_eq!(m.live_count(), 1);

        // Restoring must hand the caller a url to load a fresh WebView for.
        match m.activate(b) {
            Activation::Restored { url } => assert_eq!(url, "https://b.example"),
            other => panic!("expected restore, got {other:?}"),
        }
        assert!(m.tab(b).unwrap().is_live());
    }

    #[test]
    fn essential_kind_roundtrips() {
        let w = ws();
        let mut m = TabManager::new();
        let t = m.open("https://x.example", w);
        m.set_essential(t, true);
        assert!(matches!(m.tab(t).unwrap().kind, TabKind::Essential));
        m.set_essential(t, false);
        assert!(!m.tab(t).unwrap().is_essential());
    }
}
