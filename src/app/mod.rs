//! Main application module: wiring `AppState` into Iced via the application
//! builder pattern (`iced::application`), handling updates, building the view
//! tree, scheduling subscriptions, and setting the theme.

mod config;
mod session;
mod state;

pub use session::Session;
pub use state::{AppState, Flags, Message};

use iced::widget::{button, column, container, row, stack, text, text_input};
use iced::{Element, Length, Subscription, Task};

use crate::app::state::{CONTENT_GAP, NAV_BAR_HEIGHT, TabHistory};
use crate::tab::{Activation, TabId};

pub fn title(state: &AppState) -> String {
    let active_title = state
        .tabs
        .active()
        .map(|t| t.display_title())
        .unwrap_or_else(|| "New Tab".to_string());
    format!("{active_title} — Zen Browser")
}

pub fn update(state: &mut AppState, message: Message) -> Task<Message> {
    match message {
        Message::OpenUrl(url) => {
            let normalized = AppState::normalize_input(&url, &state.config.ui.home_url);
            if let Some(id) = state.tabs.active_id() {
                state.tabs.set_url(id, normalized.clone());
                state.record_navigation(id, &normalized);
                state.address_value = normalized.clone();
                let _ = state.backend.load(&normalized);
                state.webview_load(id, &normalized);
                state.webview_refresh_memory_levels();
                state.webview_layout();
            }
            state.tabs.touch_active();
            Task::none()
        }
        Message::AddressInput(val) => {
            state.address_value = val;
            Task::none()
        }
        Message::AddressSubmit => {
            let val = state.address_value.clone();
            update(state, Message::OpenUrl(val))
        }
        Message::ActivateTab(id) => {
            let act = state.tabs.activate(id);
            state.split.prune(&state.tabs);
            state.sync_address();
            match act {
                Activation::Restored { url } => {
                    let _ = state.backend.load(&url);
                    if let Some(id) = state.tabs.active_id() {
                        state.webview_load(id, &url);
                    }
                }
                Activation::AlreadyLive => {
                    if let Some((tid, u)) = state.tabs.active().map(|t| (t.id, t.url.clone())) {
                        let _ = state.backend.load(&u);
                        state.webview_load(tid, &u);
                    }
                }
                Activation::Unknown {} => {}
            }
            state.webview_refresh_memory_levels();
            state.webview_layout();
            Task::none()
        }
        Message::CloseTab(id) => {
            state.tabs.close(id);
            state.history.remove(&id);
            state.split.prune(&state.tabs);
            state.sync_address();
            state.webview_drop(id);
            state.webview_refresh_memory_levels();
            state.webview_layout();
            Task::none()
        }
        Message::NewTab => {
            let ws = state.workspaces.active();
            let home = state.config.ui.home_url.clone();
            let id = state.tabs.open(home.clone(), ws);
            state.history.insert(id, TabHistory::default());
            state.history_for(id).push(&home);
            state.sync_address();
            let _ = state.backend.load(&home);
            state.webview_load(id, &home);
            state.webview_refresh_memory_levels();
            state.webview_layout();
            Task::none()
        }
        Message::ReloadTab => {
            if let Some((tid, u)) = state.tabs.active().map(|t| (t.id, t.url.clone())) {
                let _ = state.backend.load(&u);
                state.webview_load(tid, &u);
            }
            state.tabs.touch_active();
            Task::none()
        }
        Message::GoBack => {
            if let Some(id) = state.tabs.active_id() {
                if let Some(u) = state.history_for(id).back().map(ToString::to_string) {
                    state.tabs.set_url(id, u.clone());
                    state.address_value = u.clone();
                    let _ = state.backend.load(&u);
                    state.webview_load(id, &u);
                    state.webview_refresh_memory_levels();
                    state.webview_layout();
                }
            }
            Task::none()
        }
        Message::GoForward => {
            if let Some(id) = state.tabs.active_id() {
                if let Some(u) = state.history_for(id).forward().map(ToString::to_string) {
                    state.tabs.set_url(id, u.clone());
                    state.address_value = u.clone();
                    let _ = state.backend.load(&u);
                    state.webview_load(id, &u);
                    state.webview_refresh_memory_levels();
                    state.webview_layout();
                }
            }
            Task::none()
        }
        Message::GoHome => {
            let home = state.config.ui.home_url.clone();
            update(state, Message::OpenUrl(home))
        }
        Message::ToggleEssential(id) => {
            let current = state.tabs.tab(id).map(|t| t.is_essential()).unwrap_or(false);
            state.tabs.set_essential(id, !current);
            Task::none()
        }
        Message::SuspendTab(id) => {
            if state.tabs.suspend(id).is_some() {
                // Capture screenshot before dropping the WebView
                let shot = state.webview_capture(id);
                state.tabs.attach_screenshot(id, shot);
                state.webview_drop(id);
            }
            state.split.prune(&state.tabs);
            state.webview_refresh_memory_levels();
            state.webview_layout();
            Task::none()
        }
        Message::ToggleCompact => {
            state.compact.toggle();
            state.webview_layout();
            Task::none()
        }
        Message::ToggleSplit => {
            state.split.cycle();
            state.split.fill(&state.tabs, state.tabs.active_id());
            Task::none()
        }
        Message::StartGlance(id) => {
            state.glance = Some(crate::app::state::GlanceState {
                tab: id,
                source: crate::app::state::GlanceSource::Hover,
            });
            Task::none()
        }
        Message::DismissGlance => {
            state.glance = None;
            Task::none()
        }
        Message::NewWorkspace(name) => {
            if !name.trim().is_empty() {
                state.workspaces.create(name);
            }
            Task::none()
        }
        Message::SwitchWorkspace(ws_id) => {
            state.workspaces.switch(ws_id);
            let ws_tabs = state.tabs.tabs_in(ws_id);
            if let Some(first) = ws_tabs.first() {
                let id = first.id;
                let _ = update(state, Message::ActivateTab(id));
            }
            Task::none()
        }
        Message::SaveSession => {
            let _ = state.config.save();
            let _ = Session::capture(state).save();
            state.status = "Session saved.".to_string();
            Task::none()
        }
        Message::Tick => {
            let pressure = state.monitor.pressure();
            state.ram_used_percent = pressure.ram_used_percent;
            let protected = state.protected_panes();
            let outcomes = state
                .tabs
                .enforce_suspension_policy(state.ram_used_percent, &state.policy, &protected);
            if !outcomes.is_empty() {
                let suspended: Vec<TabId> = outcomes.iter().map(|o| o.tab_id).collect();
                state.last_suspend = outcomes;
                for id in suspended {
                    // Capture screenshot before dropping the WebView
                    let shot = state.webview_capture(id);
                    state.tabs.attach_screenshot(id, shot);
                    state.webview_drop(id);
                }
            }
            state.webview_refresh_memory_levels();
            state.webview_layout();
            Task::none()
        }
        Message::IcedEvent(event, status) => {
            state.apply_event(&event, status);
            Task::none()
        }
        #[cfg(all(target_os = "windows", feature = "win-webview2"))]
        Message::WindowHandleReady(nz) => {
            if let Some(h) = nz {
                state.webview.set_hwnd(h);
            }
            // Prime the active tab's WebView now that the HWND exists
            // (session restore revived it in `AppState::init` before the
            // pool could parent a WebView).
            if let Some(id) = state.tabs.active_id() {
                let (live, url) = state
                    .tabs
                    .tab(id)
                    .map(|t| {
                        (
                            matches!(t.state, crate::tab::state::TabState::Live { .. }),
                            t.url.clone(),
                        )
                    })
                    .unwrap_or_else(|| (false, String::new()));
                if live {
                    state.webview_load(id, &url);
                }
            }
            state.webview_layout();
            Task::none()
        }
        #[cfg(all(target_os = "windows", feature = "win-webview2"))]
        Message::WindowResized(size) => {
            state.window_size = size;
            state.webview_layout();
            Task::none()
        }
    }
}

pub fn view(state: &AppState) -> Element<'_, Message> {
    let active_id = state.tabs.active_id();
    let can_back = active_id
        .and_then(|id| state.history.get(&id))
        .map_or(false, |h| h.can_go_back());
    let can_forward = active_id
        .and_then(|id| state.history.get(&id))
        .map_or(false, |h| h.can_go_forward());

    let nav_bar = row![
        button(text("◀"))
            .on_press_maybe(can_back.then_some(Message::GoBack))
            .padding(6),
        button(text("▶"))
            .on_press_maybe(can_forward.then_some(Message::GoForward))
            .padding(6),
        button(text("⌂")).on_press(Message::GoHome).padding(6),
        text_input("Enter URL or search...", &state.address_value)
            .id(state.address_input.clone())
            .on_input(Message::AddressInput)
            .on_submit(Message::AddressSubmit)
            .width(Length::Fill),
        button(text("🗔 Split")).on_press(Message::ToggleSplit).padding(6),
        button(text(if state.compact.enabled { "Compact [On]" } else { "Compact" }))
            .on_press(Message::ToggleCompact)
            .padding(6),
        button(text("💾")).on_press(Message::SaveSession).padding(6),
    ]
    .spacing(8)
    .align_y(iced::alignment::Vertical::Center)
    .height(NAV_BAR_HEIGHT);

    // The iced side of the embedding: on Windows + `win-webview2` the real
    // WebViews are native child HWNDs placed over this rectangle, so the iced
    // tree only needs a transparent filler of identical geometry. Other
    // builds show a text panel instead. `cfg!` (not `#[cfg]` inside
    // `column!`'s argument list, which the macro cannot match) picks the
    // branch at compile time.
    let webview_slot: Element<Message> = if cfg!(all(
        target_os = "windows",
        feature = "win-webview2"
    )) {
        container(
            iced::widget::Space::new(Length::Fill, Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    } else {
        let current_url = state
            .tabs
            .active()
            .map(|t| t.url.clone())
            .unwrap_or_else(|| state.config.ui.home_url.clone());
        container(
            text(format!(
                "WebView Container [{}] — URL: {current_url}",
                state.backend.name()
            ))
            .size(16),
        )
        .padding(CONTENT_GAP)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    };

    let content_area = column![nav_bar, webview_slot]
        .spacing(CONTENT_GAP)
        .width(Length::Fill)
        .height(Length::Fill);

    let sidebar_width = if state.compact.sidebar_shown() {
        state.config.ui.sidebar_width
    } else {
        0.0
    };

    let sidebar = if sidebar_width > 0.0 {
        let ws_active = state.workspaces.active();
        let ws_tabs = state.tabs.tabs_in(ws_active);

        let mut tab_list = column![text("Workspaces").size(14)].spacing(6);
        for ws in state.workspaces.all() {
            let prefix = if ws.id == ws_active { "▪ " } else { "   " };
            tab_list = tab_list.push(
                button(text(format!("{prefix}{}", ws.name)))
                    .on_press(Message::SwitchWorkspace(ws.id))
                    .width(Length::Fill),
            );
        }

        tab_list = tab_list.push(text("Tabs").size(14));
        for t in ws_tabs {
            let active_marker = if Some(t.id) == active_id { "▶ " } else { "   " };
            let state_badge = if t.is_live() { "" } else { " ⏸" };
            let title = if t.title.is_empty() { &t.url } else { &t.title };
            let label = format!("{active_marker}{title}{state_badge}");

            let row_item = row![
                button(text(label))
                    .on_press(Message::ActivateTab(t.id))
                    .width(Length::Fill),
                button(text(if t.is_essential() { "★" } else { "☆" }))
                    .on_press(Message::ToggleEssential(t.id)),
                button(text("×"))
                    .on_press(Message::CloseTab(t.id)),
            ]
            .spacing(4);

            tab_list = tab_list.push(row_item);
        }

        tab_list = tab_list.push(
            button(text("+ New Tab"))
                .on_press(Message::NewTab)
                .width(Length::Fill),
        );

        tab_list = tab_list.push(text(state.status_line()).size(12));

        container(tab_list)
            .padding(12)
            .width(sidebar_width)
            .height(Length::Fill)
    } else {
        container(
            iced::widget::Space::new(Length::Shrink, Length::Fill),
        )
        .width(0)
        .height(Length::Fill)
    };

    let main_layout = row![sidebar, content_area]
        .width(Length::Fill)
        .height(Length::Fill);

    if let Some(glance) = state.glance {
        let glance_tab_title = state
            .tabs
            .tab(glance.tab)
            .map(|t| t.display_title())
            .unwrap_or_else(|| "Unknown Tab".to_string());

        // Try to get the screenshot preview from the tab (suspended only)
        let preview: Option<iced::widget::image::Handle> = state
            .tabs
            .tab(glance.tab)
            .and_then(|t| {
                // Get screenshot from suspended snapshot
                let screenshot = match &t.state {
                    crate::tab::state::TabState::Suspended(snap) => snap.screenshot_preview.clone(),
                    _ => None, // Not suspended
                };
                screenshot.map(|png| iced::widget::image::Handle::from_bytes(png))
            });

        let screenshot_view = if let Some(ref handle) = preview {
            button(iced::widget::image::viewer(handle.clone()))
                .width(300)
                .height(200)
                .on_press(Message::ActivateTab(glance.tab))
        } else {
            button(
                text("Screenshot unavailable — tab may be too new to capture.")
                    .size(12)
            )
            .width(300)
            .height(200)
        };

        let has_screenshot = preview.is_some();

        let glance_card = container(
            column![
                text(format!("Glance Preview: {glance_tab_title}")).size(18),
                screenshot_view,
                text(if has_screenshot {
                    "Click image to restore and open."
                } else {
                    "Background tab is suspended. Click button to restore."
                }).size(12),
                row![
                    button(text("Restore & Open"))
                        .on_press(Message::ActivateTab(glance.tab)),
                    button(text("Close Preview"))
                        .on_press(Message::DismissGlance),
                ]
                .spacing(8)
            ]
            .spacing(12)
        )
        .padding(24)
        .center_x(Length::Fill)
        .center_y(Length::Fill);

        let s = stack![main_layout, glance_card];
        return s.into();
    }

    main_layout.into()
}

pub fn theme(_state: &AppState) -> iced::Theme {
    iced::Theme::Dark
}

pub fn subscription(_state: &AppState) -> Subscription<Message> {
    Subscription::batch(vec![
        iced::time::every(std::time::Duration::from_secs(1)).map(|_| Message::Tick),
        #[cfg(all(target_os = "windows", feature = "win-webview2"))]
        iced::window::resize_events()
            .map(|(_id, size)| Message::WindowResized(size)),
        iced::event::listen_with(
            |event, status, _window_id| match event {
                iced::event::Event::Mouse(iced::mouse::Event::CursorMoved { .. })
                | iced::event::Event::Keyboard(iced::keyboard::Event::KeyPressed { .. }) => {
                    Some(Message::IcedEvent(event, status))
                }
                _ => None,
            },
        ),
    ])
}
