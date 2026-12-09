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
                use iced::window::raw_window_handle::RawWindowHandle;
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

/// Startup diagnostics: a release build of this app is a GUI-subsystem exe
/// (`windows_subsystem = "windows"` above) with `panic = "abort"` and no
/// console — so a panic, or an iced::Error out of `run`, would otherwise
/// terminate the process with zero visible output (no window, no error).
/// This makes both observable:
/// - a panic writes `zen-rust-browser-panic.log` next to the exe (and
///   prints it when a console is attached, e.g. a debug build),
/// - a failed startup prints the error instead of exiting silently.
fn install_startup_diagnostics() {
    std::panic::set_hook(Box::new(|info| {
        let msg = describe_panic(info);
        eprintln!("{msg}");
        // Next to the exe is where a test unpack will look; fall back to
        // the CWD if that directory is not writable.
        let exe_log = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("zen-rust-browser-panic.log")));
        let target =
            exe_log.unwrap_or_else(|| std::path::PathBuf::from("zen-rust-browser-panic.log"));
        let _ = std::fs::write(&target, &msg);
    }));
}

fn describe_panic(info: &std::panic::PanicHookInfo) -> String {
    let payload = info
        .payload()
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| info.payload().downcast_ref::<String>().map(|s| s.clone()))
        .unwrap_or_else(|| "unknown panic".to_string());
    let location = info
        .location()
        .map(|l| l.to_string())
        .unwrap_or_default();
    let backtrace = std::backtrace::Backtrace::capture().to_string();
    format!(
        "panic: {payload}\n  at {location}\n\nbacktrace:\n{backtrace}\n"
    )
}

fn main() {
    install_startup_diagnostics();
    if let Err(e) = run() {
        let msg = format!("zen-rust-browser: startup failed: {e:?}");
        eprintln!("{msg}");
        // A release build is GUI-subsystem with no console, so a failed
        // startup would otherwise exit silently — write the reason next to
        // the exe where the test run will look.
        if let Some(dir) =
            std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf()))
        {
            let _ = std::fs::write(dir.join("zen-rust-browser-startup.log"), &msg);
        }
    }
}

fn run() -> iced::Result {
    iced::application(title, update, view)
        .subscription(subscription)
        .theme(theme)
        .run_with(|| (AppState::init(Flags::load()), startup_task()))
}