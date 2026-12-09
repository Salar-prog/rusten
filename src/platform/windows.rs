//! Windows-primary platform helpers (plan §Phase 1: Windows platform setup).

use std::path::Path;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::ProcessStatus::{
    GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
};
use windows::Win32::System::Threading::GetCurrentProcess;

/// Working set of this process via `GetProcessMemoryInfo` — the figure that
/// matches Task Manager, and what the plan wants for precise pressure
/// tracking (`Win32_System_Memory` / `Win32_System_ProcessStatus`).
pub fn current_process_working_set_bytes() -> Option<u64> {
    unsafe {
        let handle = HANDLE(GetCurrentProcess().0);
        let mut counters = PROCESS_MEMORY_COUNTERS::default();
        GetProcessMemoryInfo(
            handle,
            &mut counters,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        )
        .map(|_| counters.WorkingSetSize as u64)
        .ok()
    }
}

/// True when the Evergreen WebView2 runtime is installed, i.e. the folder
/// `%ProgramFiles(x86)%\Microsoft\EdgeWebView\Application` exists.
pub fn webview2_runtime_available() -> bool {
    for var in ["ProgramFiles(x86)", "ProgramW6432", "ProgramFiles"] {
        if let Ok(dir) = std::env::var(var) {
            if Path::new(&dir)
                .join(r"Microsoft\EdgeWebView\Application")
                .is_dir()
            {
                return true;
            }
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Native WebView2 pool. Only compiled when `win-webview2` is enabled: it pulls
// in `wry` (WebView2). The whole module is already Windows-only, so this just
// adds the feature gate on top.
// ---------------------------------------------------------------------------
#[cfg(feature = "win-webview2")]
mod webview2 {
    use std::collections::HashMap;
    use std::num::NonZeroIsize;
    use std::path::PathBuf;

    use wry::{
        MemoryUsageLevel, WebContext, WebView, WebViewBuilder, WebViewExtWindows,
        raw_window_handle,
    };

    use crate::tab::TabId;
    use crate::ui::webview_host::WebBackend;

    // Native screenshot capture via ICoreWebView2::CapturePreview (PNG bytes).
    // This runs while the WebView is still alive — before drop_tab().
    use webview2_com::CapturePreviewCompletedHandler;
    use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG;
    use windows::Win32::System::Com::{IStream, STATSTG, STATFLAG_DEFAULT, STREAM_SEEK_SET};
    use windows::Win32::UI::Shell::SHCreateMemStream;

    /// One native WebView per *live* tab, all sharing a single profile
    /// (`WebContext`) so cookies, cache and logins persist across tabs and
    /// across app restarts.
    ///
    /// This type is `!Send` (a `WebView` owns a COM controller and a child
    /// HWND), so it lives on `AppState` — which iced keeps on the UI thread —
    /// and never crosses a `Send` boundary. Suspension destroys the entry (a
    /// `WebView` is torn down in `Drop`); restoring a suspended tab reloads it
    /// from the url `TabManager` keeps.
    pub struct WebViewPool {
        context: WebContext,
        views: HashMap<TabId, WebView>,
        cached_hwnd: Option<NonZeroIsize>,
    }

    impl WebViewPool {
        /// `data_dir` (usually the config dir / "webview-data") pins the
        /// profile; pass `None` for a per-launch temp profile.
        pub fn new(data_dir: Option<PathBuf>) -> Self {
            Self {
                context: WebContext::new(data_dir),
                views: HashMap::new(),
                cached_hwnd: None,
            }
        }

        /// Cache the parent window's HWND (delivered by `WindowHandleReady`).
        pub fn set_hwnd(&mut self, hwnd: NonZeroIsize) {
            self.cached_hwnd = Some(hwnd);
        }

        /// Ensure a live WebView for `id` pointed at `url`: create the child
        /// WebView on first use, otherwise just navigate the existing one.
        pub fn load(&mut self, id: TabId, url: &str) -> Result<(), String> {
            match self.views.get_mut(&id) {
                Some(view) => view.load_url(url).map_err(|e| e.to_string()),
                None => {
                    // Copy the HWND out first: `new_as_child` takes `&self` on
                    // the handle, but `with_web_context` needs `&mut self`, so
                    // the handle must not still borrow `self`.
                    let nz = *self
                        .cached_hwnd
                        .as_ref()
                        .ok_or_else(|| "window handle not ready".to_string())?;
                    let raw = raw_window_handle::RawWindowHandle::Win32(
                        raw_window_handle::Win32WindowHandle::new(nz),
                    );
                    // SAFETY: `nz` is the live HWND of our own iced window,
                    // read on the UI thread, so it belongs to this thread.
                    let handle = unsafe { raw_window_handle::WindowHandle::borrow_raw(raw) };
                    let view = WebViewBuilder::new_as_child(&handle)
                        .with_web_context(&mut self.context)
                        .with_url(url)
                        .build()
                        .map_err(|e| e.to_string())?;
                    self.views.insert(id, view);
                    Ok(())
                }
            }
        }

        /// Destroy a tab's WebView (on suspend / close). Dropped on removal.
        pub fn drop_tab(&mut self, id: TabId) {
            self.views.remove(&id);
        }

        /// Position every live WebView into the content rect and make only
        /// the active view visible. wry converts the logical coordinates to
        /// physical using the parent HWND's DPI internally, so these are iced
        /// logical pixels. Child views only (`new_as_child`), which is how we
        /// build them.
        ///
        /// Hiding the background views is where the "0% CPU on suspended /
        /// background tabs" promise comes from: `SetIsVisible(false)` stops
        /// compositing for that view.
        pub fn relayout(
            &mut self,
            active: Option<TabId>,
            x: f32,
            y: f32,
            w: f32,
            h: f32,
        ) {
            let rect = wry::Rect {
                position: wry::dpi::LogicalPosition::new(x, y).into(),
                size: wry::dpi::LogicalSize::new(w, h).into(),
            };
            for (id, view) in self.views.iter() {
                let _ = view.set_bounds(rect);
                let _ = view.set_visible(Some(*id) == active);
            }
        }

        /// The product-defining optimisation: the active tab runs at the
        /// "Normal" memory target, every background tab at "Low".
        pub fn set_memory_levels(&mut self, active: Option<TabId>) {
            for (id, view) in self.views.iter() {
                let level = if Some(*id) == active {
                    MemoryUsageLevel::Normal
                } else {
                    MemoryUsageLevel::Low
                };
                let _ = view.set_memory_usage_level(level);
            }
        }

        /// Capture a PNG screenshot of the live WebView via
        /// `ICoreWebView2::CapturePreview`. Returns `None` if the tab isn't
        /// live, the engine fails, or the stream read-back fails.
        ///
        /// Must be called **before** `drop_tab` for the same `id`.
        pub fn capture(&self, id: TabId) -> Option<Vec<u8>> {
            let view = self.views.get(&id)?;
            let controller = view.controller(); // wry WebViewExtWindows
            let webview: _ = unsafe { controller.CoreWebView2() }.ok()?;
            let stream: IStream = unsafe { SHCreateMemStream(None) }?;

            // The capture closure is `move` (the generated
            // `wait_for_async_operation` takes `Box<dyn FnOnce>` with no
            // lifetime, so it must own its captures), but `stream` is still
            // used below to read the PNG back — hand the closure its own
            // cheap handle copy (ICOM handles clone as a pointer copy).
            let capture_stream = stream.clone();
            // One-field completed closure: CapturePreviewCompletedHandler(interface, HRESULT)
            // -> arg_1 = HRESULT -> ClosureArg::Output = windows::core::Result<()>
            // Completed closure type: Box<dyn FnOnce(windows::core::Result<()>) -> windows::core::Result<()>>
            CapturePreviewCompletedHandler::wait_for_async_operation(
                Box::new(move |handler| unsafe {
                    webview
                        .CapturePreview(
                            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG,
                            &capture_stream,
                            &handler,
                        )
                        .map_err(Into::into) // windows::core::Error -> webview2_com::Error
                }),
                Box::new(|r| r), // passthrough: Result<()> -> Result<()>
            )
            .ok()?;

            // Read PNG bytes from the grown IStream
            let mut stat = unsafe { core::mem::zeroed::<STATSTG>() };
            unsafe { stream.Stat(&mut stat, STATFLAG_DEFAULT) }.ok()?;
            let size = stat.cbSize as usize;
            if size == 0 {
                return None;
            }
            let mut buf = vec![0u8; size];
            unsafe { stream.Seek(0, STREAM_SEEK_SET, None) }.ok()?;
            if unsafe { stream.Read(buf.as_mut_ptr().cast(), size.try_into().unwrap_or(0), None) }.is_err() {
                return None;
            }
            Some(buf)
        }
    }

    /// `WebBackend` seam implementation for Windows. The single-URL trait
    /// methods are no-ops here: real rendering is driven per-tab through
    /// [`WebViewPool`], which a `dyn WebBackend` cannot carry a `TabId` to.
    pub struct WebView2Backend {}

    impl WebView2Backend {
        pub fn new() -> Result<Self, String> {
            Ok(Self {})
        }
    }

    impl WebBackend for WebView2Backend {
        fn name(&self) -> &str {
            "webview2"
        }
        fn load(&mut self, _url: &str) -> Result<(), String> {
            Ok(())
        }
        fn resize(&mut self, _width: u32, _height: u32) -> Result<(), String> {
            Ok(())
        }
        fn close(&mut self) -> Result<(), String> {
            Ok(())
        }
    }
}

#[cfg(feature = "win-webview2")]
pub use webview2::{WebView2Backend, WebViewPool};
