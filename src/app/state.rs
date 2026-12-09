//! Application state: the message protocol, `AppState`, and the pure state
//! logic `app::update` drives. Everything here is testable without a window:
//! the update function in `mod.rs` only orchestrates.

use std::collections::HashMap;

use iced::widget::text_input;

use crate::app::config::{Config, UiSection};
use crate::suspension::{ResourceMonitor, SuspendOutcome, SuspensionPolicy};
use crate::tab::{Activation, TabId, TabManager, WorkspaceId, WorkspaceManager};
use crate::ui::webview_host::{self, WebBackend};

/// Geometry shared between the iced layout and the native WebView rect — see
/// `AppState::webview_layout`. The iced nav bar is drawn at exactly
/// `NAV_BAR_HEIGHT` and the webview area begins `CONTENT_GAP` below it, so
/// these two values must never drift apart.
pub const NAV_BAR_HEIGHT: f32 = 44.0;
/// Gap between the nav bar and the webview/content area.
pub const CONTENT_GAP: f32 = 12.0;

/// Everything the UI can ask the app to do (HANDOVER.md §6 step 3).
///
/// `AddressSubmit` is the one addition to the handover list: `TextInput`'s
/// `on_submit` needs a message with no payload, so Enter reads the url from
/// `AppState::address_value` rather than from the event.
#[derive(Debug, Clone)]
pub enum Message {
    /// Navigate the active tab (already-normalized url from the caller).
    OpenUrl(String),
    AddressInput(String),
    AddressSubmit,
    ActivateTab(TabId),
    CloseTab(TabId),
    NewTab,
    ReloadTab,
    GoBack,
    GoForward,
    GoHome,
    ToggleEssential(TabId),
    SuspendTab(TabId),
    ToggleCompact,
    ToggleSplit,
    StartGlance(TabId),
    DismissGlance,
    NewWorkspace(String),
    SwitchWorkspace(WorkspaceId),
    SaveSession,
    /// One-second heartbeat: sample RAM, enforce the suspension policy.
    Tick,
    /// Raw window event, forwarded by `event::listen_with` (compact-mode
    /// edge-hover and keyboard shortcuts — iced 0.13 has no widget shortcut).
    IcedEvent(iced::event::Event, iced::event::Status),
    /// (Windows + `win-webview2`) Our window's raw HWND, fetched once at
    /// startup in `main`, so the native WebView pool can parent a child WebView
    /// to our own iced window. Only delivered when a real renderer is linked.
    #[cfg(all(target_os = "windows", feature = "win-webview2"))]
    WindowHandleReady(Option<std::num::NonZeroIsize>),
    /// (Windows + `win-webview2`) The window was resized; reposition the
    /// native child WebViews into the new content rect (subscribed to via
    /// `iced::window::resize_events()`).
    #[cfg(all(target_os = "windows", feature = "win-webview2"))]
    WindowResized(iced::Size),
}

/// Startup flags handed to `run_with`.
#[derive(Debug, Clone, Default)]
pub struct Flags {
    pub config: Config,
}

impl Flags {
    pub fn load() -> Self {
        Self {
            config: Config::load(),
        }
    }
}

/// How many panes Split View shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SplitLayout {
    #[default]
    Single,
    Columns2,
    Columns3,
}

impl SplitLayout {
    /// Number of live tabs Split View wants on screen.
    pub fn slots(self) -> usize {
        match self {
            SplitLayout::Single => 0,
            SplitLayout::Columns2 => 2,
            SplitLayout::Columns3 => 3,
        }
    }

    pub fn next(self) -> Self {
        match self {
            SplitLayout::Single => SplitLayout::Columns2,
            SplitLayout::Columns2 => SplitLayout::Columns3,
            SplitLayout::Columns3 => SplitLayout::Single,
        }
    }
}

/// Split View pane bookkeeping. Panes are *protected* from auto-suspension:
/// a pane the user is looking at must never go to sleep underneath them.
#[derive(Debug, Clone, Default)]
pub struct SplitState {
    pub layout: SplitLayout,
    pub focused: usize,
    pub panes: Vec<TabId>,
}

impl SplitState {
    pub fn is_active(&self) -> bool {
        self.layout != SplitLayout::Single && self.panes.len() > 1
    }

    pub fn set_layout(&mut self, layout: SplitLayout) {
        self.layout = layout;
        self.panes.clear();
        self.focused = 0;
    }

    pub fn cycle(&mut self) {
        let next = self.layout.next();
        self.set_layout(next);
    }

    /// Fill the pane slots, prioritising the active tab then other live tabs.
    pub fn fill(&mut self, tabs: &TabManager, active: Option<TabId>) {
        self.panes.clear();
        let slots = self.layout.slots();
        if slots == 0 {
            return;
        }
        let mut pool: Vec<TabId> = Vec::with_capacity(tabs.count());
        if let Some(a) = active {
            pool.push(a);
        }
        pool.extend(
            tabs.tabs()
                .iter()
                .filter(|t| t.is_live() && Some(t.id) != active)
                .map(|t| t.id),
        );
        self.panes.extend(pool.into_iter().take(slots));
        self.focused = self.focused.min(self.panes.len().saturating_sub(1));
    }

    /// Drop tabs that were closed while paneled.
    pub fn prune(&mut self, tabs: &TabManager) {
        self.panes.retain(|id| tabs.tab(*id).is_some());
        if self.panes.is_empty() {
            self.focused = 0;
        } else {
            self.focused = self.focused.min(self.panes.len() - 1);
        }
    }
}

/// Who asked for a Glance preview (affects dismissal behaviour).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlanceSource {
    Hover,
    Shortcut,
}

/// Glance = preview of a (usually suspended) tab. The renderer (later phase)
/// draws `tab.url`, its title and `Snapshot`s metadata in a centred card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlanceState {
    pub tab: TabId,
    pub source: GlanceSource,
}

/// Zen Compact Mode: the sidebar collapses to nothing and reappears when the
/// cursor enters the left edge band.
///
/// `on_cursor_moved` takes a bare x-coordinate because the value arrives from
/// `mouse::Event::CursorMoved { position }`, not from a widget callback.
#[derive(Debug, Clone)]
pub struct CompactModeState {
    pub enabled: bool,
    pub sidebar_visible: bool,
    pub hover_edge_threshold_px: f32,
    pub sidebar_width: f32,
}

impl CompactModeState {
    pub fn new(ui: &UiSection) -> Self {
        Self {
            enabled: ui.compact_mode,
            sidebar_visible: !ui.compact_mode,
            hover_edge_threshold_px: ui.hover_edge_threshold_px,
            sidebar_width: ui.sidebar_width,
        }
    }

    pub fn toggle(&mut self) {
        self.enabled = !self.enabled;
        // Leaving compact mode pins the sidebar back on; entering it hides.
        self.sidebar_visible = !self.enabled;
    }

    pub fn reveal(&mut self) {
        self.sidebar_visible = true;
    }

    /// Hysteresis: show inside the edge band, hide once past the sidebar.
    /// Outside that window the state holds, so a cursor sitting mid-sidebar
    /// (or a click that lands at the sidebar edge) does not flicker it away.
    pub fn on_cursor_moved(&mut self, x: f32) {
        if !self.enabled {
            return;
        }
        if x <= self.hover_edge_threshold_px {
            self.sidebar_visible = true;
        } else if x > self.sidebar_width {
            self.sidebar_visible = false;
        }
    }

    /// Is the sidebar taking horizontal space right now?
    pub fn sidebar_shown(&self) -> bool {
        !self.enabled || self.sidebar_visible
    }
}

/// Per-tab navigation history (in-memory; survives suspension because it
/// lives beside the tab, not inside the WebView).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct TabHistory {
    pub entries: Vec<String>,
    pub index: usize,
}

impl TabHistory {
    pub fn push(&mut self, url: &str) {
        if self.entries.get(self.index).map(|s| s.as_str()) == Some(url) {
            return;
        }
        if self.index + 1 < self.entries.len() {
            self.entries.truncate(self.index + 1);
        }
        self.entries.push(url.to_string());
        self.index = self.entries.len() - 1;
    }

    pub fn back(&mut self) -> Option<&str> {
        if self.index == 0 {
            return None;
        }
        self.index -= 1;
        self.entries.get(self.index).map(|s| s.as_str())
    }

    pub fn forward(&mut self) -> Option<&str> {
        if self.index + 1 >= self.entries.len() {
            return None;
        }
        self.index += 1;
        self.entries.get(self.index).map(|s| s.as_str())
    }

    pub fn can_go_back(&self) -> bool {
        self.index > 0
    }

    pub fn can_go_forward(&self) -> bool {
        self.index + 1 < self.entries.len()
    }
}

/// Root application state.
pub struct AppState {
    pub config: Config,
    pub policy: SuspensionPolicy,
    pub tabs: TabManager,
    pub workspaces: WorkspaceManager,
    pub monitor: ResourceMonitor,
    /// The single rendering seam. `None` until Phase 1 wires a real backend.
    pub backend: Box<dyn WebBackend>,
    /// (Windows + `win-webview2`) One native WebView per live tab. `!Send`,
    /// so it lives on `AppState` (UI thread) and never crosses a `Task`
    /// boundary. The single-URL `backend` trait seam stays for cross-platform
    /// builds, where this field does not exist.
    #[cfg(all(target_os = "windows", feature = "win-webview2"))]
    pub webview: crate::platform::windows::WebViewPool,
    pub compact: CompactModeState,
    pub split: SplitState,
    pub glance: Option<GlanceState>,
    pub address_input: text_input::Id,
    pub address_value: String,
    pub history: HashMap<TabId, TabHistory>,
    /// Diagnostics for the status strip (also asserted in tests).
    pub last_suspend: Vec<SuspendOutcome>,
    pub ram_used_percent: f32,
    pub status: String,
    /// (Windows + `win-webview2`) Current window size, fed by
    /// `Message::WindowResized` so `webview_layout()` can compute the native
    /// content rect without async window queries.
    #[cfg(all(target_os = "windows", feature = "win-webview2"))]
    pub window_size: iced::Size,
}

impl AppState {
    pub fn init(flags: Flags) -> Self {
        let config = flags.config;
        let policy = config.suspension.to_policy();
        let mut backend = webview_host::backend_from_config(&config.backend.engine);
        let home = config.ui.home_url.clone();

        // Restore the saved session (if any): every tab comes back
        // *suspended* — zero WebView cost until the user clicks one — and
        // only the saved active tab is revived immediately. A missing or
        // malformed session file falls back to the fresh home-tab flow.
        let mut workspaces = WorkspaceManager::with_default();
        let mut tabs = TabManager::new();
        let mut history = HashMap::new();
        let mut address_value = home.clone();
        let mut restored_active = false;

        if let Some(session) = crate::app::session::Session::load() {
            workspaces = WorkspaceManager::from_session(session.workspaces, session.active_workspace);
            for st in &session.tabs {
                tabs.insert_suspended(st.id, st.url.clone(), st.title.clone(), st.workspace_id);
                if st.essential {
                    tabs.set_essential(st.id, true);
                }
                history.insert(st.id, st.history.clone());
            }
            if let Some(active) = session.active_tab {
                match tabs.activate(active) {
                    Activation::Restored { url } => {
                        let _ = backend.load(&url);
                        address_value = url;
                        restored_active = true;
                    }
                    Activation::AlreadyLive => {
                        if let Some(t) = tabs.tab(active) {
                            address_value = t.url.clone();
                        }
                        restored_active = true;
                    }
                    Activation::Unknown => {}
                }
            }
        }

        // Fresh start (or a session with no restorable active tab): open the
        // home tab live and seed its history.
        if !restored_active {
            let first = tabs.open(home.clone(), workspaces.active());
            let mut h = TabHistory::default();
            h.push(&home);
            history.insert(first, h);
            address_value = home;
        }

        Self {
            backend,
            #[cfg(all(target_os = "windows", feature = "win-webview2"))]
            webview: Self::init_webview_pool(&config),
            #[cfg(all(target_os = "windows", feature = "win-webview2"))]
            window_size: iced::Size::new(1024.0, 768.0),
            compact: CompactModeState::new(&config.ui),
            config,
            policy,
            tabs,
            workspaces,
            monitor: ResourceMonitor::default(),
            split: SplitState::default(),
            glance: None,
            address_input: text_input::Id::new("browser-address"),
            address_value,
            history,
            last_suspend: Vec::new(),
            ram_used_percent: 0.0,
            status: String::new(),
        }
    }

    /// (Windows + `win-webview2`) Pin the shared WebView2 profile to a folder
    /// beside the config dir so cookies/cache survive restarts; fall back to a
    /// per-launch temp profile if that dir cannot be resolved.
    #[cfg(all(target_os = "windows", feature = "win-webview2"))]
    fn init_webview_pool(config: &Config) -> crate::platform::windows::WebViewPool {
        let data_dir = config
            .save_path()
            .parent()
            .map(|d| d.join("webview-data"));
        crate::platform::windows::WebViewPool::new(data_dir)
    }

    /// Drive the native WebView pool from `app::update`: navigate a live tab
    /// (`webview_load`), tear down a suspended/closed one (`webview_drop`),
    /// and re-assert memory targets (`webview_refresh_memory_levels`). Real
    /// work only under Windows + `win-webview2`; elsewhere no-op stubs so
    /// `update()` calls them unconditionally.
    #[cfg(all(target_os = "windows", feature = "win-webview2"))]
    pub fn webview_load(&mut self, id: TabId, url: &str) {
        let _ = self.webview.load(id, url);
    }

    #[cfg(not(all(target_os = "windows", feature = "win-webview2")))]
    pub fn webview_load(&mut self, _id: TabId, _url: &str) {}

    #[cfg(all(target_os = "windows", feature = "win-webview2"))]
    pub fn webview_drop(&mut self, id: TabId) {
        self.webview.drop_tab(id);
    }

    #[cfg(not(all(target_os = "windows", feature = "win-webview2")))]
    pub fn webview_drop(&mut self, _id: TabId) {}

    #[cfg(all(target_os = "windows", feature = "win-webview2"))]
    pub fn webview_refresh_memory_levels(&mut self) {
        self.webview.set_memory_levels(self.tabs.active_id());
    }

    #[cfg(not(all(target_os = "windows", feature = "win-webview2")))]
    pub fn webview_refresh_memory_levels(&mut self) {}

    /// Capture a PNG screenshot of a live WebView before it is suspended/dropped.
    /// Windows + `win-webview2` uses native CapturePreview; other platforms return None.
    #[cfg(all(target_os = "windows", feature = "win-webview2"))]
    pub fn webview_capture(&self, id: TabId) -> Option<Vec<u8>> {
        self.webview.capture(id)
    }

    #[cfg(not(all(target_os = "windows", feature = "win-webview2")))]
    pub fn webview_capture(&self, _id: TabId) -> Option<Vec<u8>> {
        None
    }

    /// Position the live child WebViews into the content rect and hide the
    /// background ones (which stops their compositing — the source of the
    /// "0% CPU on background tabs" promise). Called after tab changes and
    /// on window resize / compact toggle so the native views track the iced
    /// layout. No-op on non-Windows builds.
    #[cfg(all(target_os = "windows", feature = "win-webview2"))]
    pub fn webview_layout(&mut self) {
        let shown = if self.compact.sidebar_shown() {
            self.config.ui.sidebar_width
        } else {
            0.0
        };
        let x = shown;
        let y = NAV_BAR_HEIGHT + CONTENT_GAP;
        let w = self.window_size.width - x;
        let h = self.window_size.height - y;
        if w > 0.0 && h > 0.0 {
            self.webview.relayout(self.tabs.active_id(), x, y, w, h);
        }
    }

    #[cfg(not(all(target_os = "windows", feature = "win-webview2")))]
    pub fn webview_layout(&mut self) {}

    /// Tabs the suspension engine must not touch beyond its normal exemptions
    /// (the active tab and Essentials are handled inside `TabManager`).
    pub fn protected_panes(&self) -> Vec<TabId> {
        if self.split.layout == SplitLayout::Single {
            Vec::new()
        } else {
            self.split.panes.clone()
        }
    }

    pub fn history_for(&mut self, id: TabId) -> &mut TabHistory {
        self.history.entry(id).or_default()
    }

    /// Record a navigation and return the history slot to load.
    pub fn record_navigation(&mut self, tab: TabId, url: &str) {
        self.history_for(tab).push(url);
    }

    /// Turn whatever the user typed into a url. A bare host gets `https://`,
    /// anything else becomes a DuckDuckGo query.
    pub fn normalize_input(raw: &str, home: &str) -> String {
        let s = raw.trim();
        if s.is_empty() {
            return home.to_string();
        }
        if s.contains("://") || s.starts_with("about:") || s.starts_with("data:") {
            return url::Url::parse(s)
                .map(|u| u.to_string())
                .unwrap_or_else(|_| s.to_string());
        }
        let hostish = !s.contains(char::is_whitespace)
            && (s.contains('.') || s.starts_with("localhost"));
        if hostish {
            if let Ok(u) = url::Url::parse(&format!("https://{s}")) {
                return u.to_string();
            }
        }
        let query = form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>();
        format!("https://duckduckgo.com/?q={query}")
    }

    /// Sync the address bar to the active tab (called after tab switches).
    pub fn sync_address(&mut self) {
        if let Some(tab) = self.tabs.active() {
            self.address_value = tab.url.clone();
        }
    }

    /// Handle a raw window event; returns the (possibly captured) status.
    ///
    /// Only mouse + keyboard events are consumed; anything else (window,
    /// touch) passes through untouched.
    pub fn apply_event(
        &mut self,
        event: &iced::event::Event,
        status: iced::event::Status,
    ) -> iced::event::Status {
        // A widget that already captured the event owns it — never hijack
        // typing in the address field or a click on a real widget.
        let free = matches!(status, iced::event::Status::Ignored);
        match event {
            iced::event::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                if self.compact.enabled && free {
                    self.compact.on_cursor_moved(position.x);
                }
                status
            }
            iced::event::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key,
                modifiers,
                ..
            }) => {
                if free {
                    if let Some(msg) = shortcut(key, modifiers) {
                        // Only the shortcuts that need no extra state are
                        // dispatched here; the rest are handled in update().
                        if matches!(msg, Message::ToggleCompact) {
                            self.compact.toggle();
                            // The sidebar width just changed, so the native
                            // content rect moved with it.
                            self.webview_layout();
                            return iced::event::Status::Captured;
                        }
                    }
                }
                status
            }
            _ => status,
        }
    }

    /// One-line diagnostics shown in the sidebar footer.
    pub fn status_line(&self) -> String {
        let live = self.tabs.live_count();
        let total = self.tabs.count();
        let ram = if self.ram_used_percent > 0.0 {
            format!("{:.0}%", self.ram_used_percent)
        } else {
            "-".to_string()
        };
        format!("live {live}/{total} · ram {ram}")
    }
}

/// Keyboard shortcuts, decoded from a `key::Named` + modifier pair.
/// Ctrl+T / Ctrl+L / Ctrl+W / Ctrl+S all route through here so the whole
/// shortcut set lives in one place.
pub fn shortcut(
    key: &iced::keyboard::Key,
    modifiers: &iced::keyboard::Modifiers,
) -> Option<Message> {
    // Ctrl (or Cmd on macOS) required for every binding below.
    if !(modifiers.control() || modifiers.logo()) {
        return None;
    }
    match key {
        // Zen's Compact Mode toggle (Ctrl+S); the only shortcut `apply_event`
        // dispatches inline today. Ctrl+T / Ctrl+L / Ctrl+W can be added later.
        iced::keyboard::Key::Character(c) if c.eq_ignore_ascii_case("s") => {
            Some(Message::ToggleCompact)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_a_bare_host_becomes_https() {
        assert_eq!(
            AppState::normalize_input("example.com", "about:blank"),
            "https://example.com/"
        );
    }

    #[test]
    fn typing_words_becomes_a_search() {
        let url = AppState::normalize_input("rust iced webview", "about:blank");
        assert!(url.starts_with("https://duckduckgo.com/?q="), "{url}");
        assert!(url.contains("rust"), "{url}");
    }

    #[test]
    fn empty_input_falls_back_to_home() {
        assert_eq!(
            AppState::normalize_input("   ", "https://start.example"),
            "https://start.example"
        );
    }

    #[test]
    fn compact_mode_edge_band_has_hysteresis() {
        let ui = UiSection {
            compact_mode: true,
            sidebar_width: 260.0,
            hover_edge_threshold_px: 10.0,
            home_url: String::new(),
        };
        let mut c = CompactModeState::new(&ui);
        assert!(!c.sidebar_visible);

        c.on_cursor_moved(4.0); // inside the edge band -> reveal
        assert!(c.sidebar_visible);
        c.on_cursor_moved(120.0); // over the sidebar -> hold
        assert!(c.sidebar_visible);
        c.on_cursor_moved(400.0); // past the sidebar -> hide
        assert!(!c.sidebar_visible);
        assert!(c.sidebar_shown() == false);

        c.toggle(); // compact off
        assert!(!c.enabled);
        assert!(c.sidebar_shown());
    }

    #[test]
    fn history_walks_back_and_forward() {
        let mut h = TabHistory::default();
        h.push("a");
        h.push("b");
        h.push("c");
        assert!(h.can_go_back());
        assert!(!h.can_go_forward());
        assert_eq!(h.back(), Some("b"));
        assert_eq!(h.back(), Some("a"));
        assert_eq!(h.back(), None);
        assert_eq!(h.forward(), Some("b"));
        // navigating then pushing drops the forward entries
        h.push("d");
        assert_eq!(h.entries, vec!["a", "b", "d"]);
        assert!(!h.can_go_forward());
    }

    #[test]
    fn split_fill_prefers_active_then_other_live_tabs() {
        let mut app = AppState::init(Flags {
            config: Config::default(),
        });
        let ws = app.workspaces.active();
        // Close every tab init may have restored from a session file so
        // our test tabs are exact regardless of disk state.
        let ids: Vec<TabId> = app.tabs.tabs().iter().map(|t| t.id).collect();
        for id in ids {
            app.tabs.close(id);
        }
        let a = app.tabs.open("https://a.example", ws);
        let b = app.tabs.open("https://b.example", ws);
        app.tabs.activate(a);
        app.split.set_layout(SplitLayout::Columns2);
        app.split.fill(&app.tabs, app.tabs.active_id());
        assert_eq!(app.split.panes, vec![a, b]);
        assert!(app.split.is_active());
        assert_eq!(app.protected_panes(), vec![a, b]);
    }
}
