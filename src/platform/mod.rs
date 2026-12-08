//! OS abstraction. Windows is the primary target (precise per-process working
//! set via Win32, WebView2 runtime probe); Linux/macOS are secondary.

#[cfg(target_os = "windows")]
pub mod windows;
#[cfg(not(target_os = "windows"))]
pub mod unix;

/// Working set / RSS of this process in bytes, if the platform exposes it.
pub fn process_working_set_bytes() -> Option<u64> {
    #[cfg(target_os = "windows")]
    {
        windows::current_process_working_set_bytes()
    }
    #[cfg(not(target_os = "windows"))]
    {
        unix::current_process_working_set_bytes()
    }
}

/// Whether the WebView2 runtime (primary engine on Windows) is installed.
pub fn webview2_runtime_available() -> bool {
    #[cfg(target_os = "windows")]
    {
        windows::webview2_runtime_available()
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}
