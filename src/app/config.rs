//! TOML configuration.
//!
//! Resolution order for `Config::load`:
//! 1. `./config.toml` next to the binary (dev override, wins),
//! 2. `<config dir>/zen-rust-browser/config.toml` (user install),
//! 3. built-in defaults.
//!
//! Every field has a serde default, so a partial file (or an empty one) is
//! fine — the binary must never fail to start because of config.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::suspension::policy::SuspensionPolicy;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub ui: UiSection,
    pub suspension: SuspensionSection,
    pub backend: BackendSection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiSection {
    /// Start with the vertical tab sidebar collapsed (Zen Compact Mode).
    pub compact_mode: bool,
    /// Sidebar width in logical pixels when expanded.
    pub sidebar_width: f32,
    /// Cursor within this many px of the left edge reveals the sidebar.
    pub hover_edge_threshold_px: f32,
    /// Default homepage for a new tab / `GoHome`.
    pub home_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SuspensionSection {
    pub inactivity_timeout_secs: u64,
    pub max_live_tabs: usize,
    pub memory_threshold_percent: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BackendSection {
    /// `auto` | `noop`. `auto` picks WebView2 (wry) on Windows when the
    /// runtime is present and the `win-webview2` feature is built in.
    pub engine: String,
}

impl Default for UiSection {
    fn default() -> Self {
        Self {
            compact_mode: false,
            sidebar_width: 260.0,
            hover_edge_threshold_px: 10.0,
            home_url: "https://start.zen-browser.app".to_string(),
        }
    }
}

impl Default for SuspensionSection {
    fn default() -> Self {
        // Mirrors SuspensionPolicy::default so code and file agree.
        let p = SuspensionPolicy::default();
        Self {
            inactivity_timeout_secs: p.inactivity_timeout_secs,
            max_live_tabs: p.max_live_tabs,
            memory_threshold_percent: p.memory_threshold_percent,
        }
    }
}

impl Default for BackendSection {
    fn default() -> Self {
        Self {
            engine: "auto".to_string(),
        }
    }
}

impl SuspensionSection {
    pub fn to_policy(&self) -> SuspensionPolicy {
        SuspensionPolicy {
            inactivity_timeout_secs: self.inactivity_timeout_secs,
            max_live_tabs: self.max_live_tabs,
            memory_threshold_percent: self.memory_threshold_percent,
        }
    }
}

impl Config {
    fn candidate_paths() -> Vec<PathBuf> {
        let mut v = vec![PathBuf::from("config.toml")];
        if let Some(dirs) = directories::ProjectDirs::from("", "zen-rust-browser", "zen-rust-browser") {
            v.push(dirs.config_dir().join("config.toml"));
        }
        v
    }

    /// Never fails: an unreadable or malformed file falls back to defaults.
    pub fn load() -> Self {
        for path in Self::candidate_paths() {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            match toml::from_str::<Config>(&text) {
                Ok(cfg) => return cfg,
                Err(e) => {
                    eprintln!("config: ignoring {} ({e})", path.display());
                    return Self::default();
                }
            }
        }
        Self::default()
    }

    /// Where a save would go (user config dir, or `./config.toml`).
    pub fn save_path() -> PathBuf {
        directories::ProjectDirs::from("", "zen-rust-browser", "zen-rust-browser")
            .map(|d| d.config_dir().join("config.toml"))
            .unwrap_or_else(|| PathBuf::from("config.toml"))
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::save_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, toml::to_string_pretty(self)?)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_toml_fills_missing_fields_with_defaults() {
        let cfg: Config =
            toml::from_str("[suspension]\nmax_live_tabs = 1\n").unwrap();
        assert_eq!(cfg.suspension.max_live_tabs, 1);
        // untouched keys come from Default, not from zero values
        assert_eq!(cfg.suspension.inactivity_timeout_secs, 300);
        assert!((cfg.suspension.memory_threshold_percent - 80.0).abs() < f32::EPSILON);
        assert_eq!(cfg.backend.engine, "auto");
        assert!((cfg.ui.sidebar_width - 260.0).abs() < f32::EPSILON);
    }

    #[test]
    fn section_maps_onto_policy() {
        let cfg = Config {
            suspension: SuspensionSection {
                inactivity_timeout_secs: 42,
                max_live_tabs: 7,
                memory_threshold_percent: 55.0,
            },
            ..Default::default()
        };
        let p = cfg.suspension.to_policy();
        assert_eq!(p.inactivity_timeout_secs, 42);
        assert_eq!(p.max_live_tabs, 7);
        assert!((p.memory_threshold_percent - 55.0).abs() < f32::EPSILON);
    }
}
