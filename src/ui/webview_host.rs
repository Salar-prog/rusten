//! WebView host abstraction: defines the `WebBackend` trait and provides a
//! `NoopBackend` implementation (used for cross-platform fallback or when no
//! real webview engine is linked).

pub trait WebBackend {
    fn name(&self) -> &str;
    fn load(&mut self, url: &str) -> Result<(), String>;
    fn resize(&mut self, width: u32, height: u32) -> Result<(), String>;
    fn close(&mut self) -> Result<(), String>;
}

pub struct NoopBackend {
    pub current_url: String,
}

impl WebBackend for NoopBackend {
    fn name(&self) -> &str {
        "noop"
    }

    fn load(&mut self, url: &str) -> Result<(), String> {
        self.current_url = url.to_string();
        Ok(())
    }

    fn resize(&mut self, _width: u32, _height: u32) -> Result<(), String> {
        Ok(())
    }

    fn close(&mut self) -> Result<(), String> {
        Ok(())
    }
}

pub fn backend_from_config(engine: &str) -> Box<dyn WebBackend> {
    match engine {
        #[cfg(all(target_os = "windows", feature = "win-webview2"))]
        "webview2" | "auto" => crate::platform::windows::WebView2Backend::new()
            .map(|b| Box::new(b) as Box<dyn WebBackend>)
            .unwrap_or_else(|_| Box::new(NoopBackend { current_url: String::new() })),
        _ => Box::new(NoopBackend {
            current_url: String::new(),
        }),
    }
}
