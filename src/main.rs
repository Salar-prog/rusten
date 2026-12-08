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

/// One-time startup Task: fetch our own window's raw HWND (Windows only,
/// `win-webview2` only) so the native WebView pool can parent a child
/// WebView to our iced window. On every other platform / build this is a
/// no-op `Task::none()` and `main` behaves exactly as before.
fn startup_task() -> Task<crate::app::Message> {
    #[cfg(all(target_os = "windows", feature = "win-webview2"))]
    {
        iced::window::get_oldest().then(|opt| match opt {
            Some(id) => iced::window::run_with_handle(id, |handle| {
                use iced::window::raw_window_handle::{HasWindowHandle, RawWindowHandle};
                let hwnd = match handle.as_raw() {
                    RawWindowHandle::Win32(w) => Some(w.hwnd),
                    _ => None,
                };
                crate::app::Message::WindowHandleReady(hwnd)
            }),
            None => Task::none(),
        })
    }
    #[cfg(not(all(target_os = "windows", feature = "win-webview2")))]
    {
        Task::none()
    }
}

fn main() -> iced::Result {
    iced::application(title, update, view)
        .subscription(subscription)
        .theme(theme)
        .run_with(|| (AppState::init(Flags::load()), startup_task()))
}