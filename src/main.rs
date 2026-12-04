//! zen-rust-browser — a lightweight, fast, Zen-inspired web browser with
//! automatic background-tab suspension.
//!
//! Primary target: Windows (WebView2 via `wry`). Secondary: Linux / macOS.
//! The product-defining engine — the tab lifecycle state machine and the
//! suspension policy — is platform-agnostic; the actual page renderer plugs
//! in behind the `WebBackend` seam in `ui::webview_host`.

#![cfg_attr(all(not(debug_assertions), target_os = "windows"), windows_subsystem = "windows")]

mod app;
mod platform;
mod suspension;
mod tab;
mod ui;

use app::{Browser, Flags};

fn main() -> iced::Result {
    Browser::run(Flags::load())
}
