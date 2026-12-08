//! zen-rust-browser — a lightweight, fast, Zen-inspired web browser with
//! automatic background-tab suspension.
//!
//! Primary target: Windows (WebView2 via `wry`). Secondary: Linux / macOS.
//! The product-defining engine — the tab lifecycle state machine and the
//! suspension policy — is platform-agnostic; the actual page renderer plugs
//! in behind the `WebBackend` seam in `ui::webview_host`.

#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod platform;
mod suspension;
mod tab;

mod app;
mod ui;

use crate::app::{AppState, Flags, subscription, theme, title, update, view};
use iced::Task;

fn main() -> iced::Result {
    iced::application(title, update, view)
        .subscription(subscription)
        .theme(theme)
        .run_with(|| (AppState::init(Flags::load()), Task::none()))
}