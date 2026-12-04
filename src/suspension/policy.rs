//! Suspension trigger rules (plan §Key Implementation Mechanics #3).
//!
//! The *decision* of whether a tab should sleep lives here; the *enforcement*
//! (skipping Essentials and the active tab, LRU ordering, WebView destroy)
//! lives in `tab::manager::TabManager::enforce_suspension_policy`.

use serde::{Deserialize, Serialize};

use crate::tab::TabId;

/// Why a tab got suspended — surfaced in the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuspendReason {
    /// Idle longer than `inactivity_timeout_secs`.
    Timeout,
    /// More live tabs than `max_live_tabs`.
    TabLimit,
    /// System RAM above `memory_threshold_percent`.
    MemoryPressure,
    /// User clicked the suspend button (Zen "suspend tab" parity).
    Manual,
}

impl SuspendReason {
    pub fn label(&self) -> &'static str {
        match self {
            SuspendReason::Timeout => "idle timeout",
            SuspendReason::TabLimit => "live-tab limit",
            SuspendReason::MemoryPressure => "memory pressure",
            SuspendReason::Manual => "manual",
        }
    }
}

/// A tab that was just suspended.
#[derive(Debug, Clone, Copy)]
pub struct SuspendOutcome {
    pub tab_id: TabId,
    pub reason: SuspendReason,
}

/// All tunables of the suspension engine, with the plan's defaults.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SuspensionPolicy {
    /// Seconds without interaction before a background tab sleeps.
    pub inactivity_timeout_secs: u64,
    /// Hard cap on concurrently-live WebViews (the "few open tabs" promise).
    pub max_live_tabs: usize,
    /// System RAM usage percent that forces background tabs to sleep.
    pub memory_threshold_percent: f32,
}

impl Default for SuspensionPolicy {
    fn default() -> Self {
        Self {
            // Plan defaults: 5 min idle, 3 live tabs on Windows, 80% RAM.
            inactivity_timeout_secs: 300,
            max_live_tabs: 3,
            memory_threshold_percent: 80.0,
        }
    }
}

impl SuspensionPolicy {
    /// Reason to suspend an idle *live background* tab, or None to leave it
    /// awake. Priority: memory pressure > live-tab cap > idle timeout.
    pub fn suspend_reason(
        &self,
        idle_secs: u64,
        live_count: usize,
        system_ram_used_percent: f32,
    ) -> Option<SuspendReason> {
        if system_ram_used_percent > self.memory_threshold_percent {
            Some(SuspendReason::MemoryPressure)
        } else if live_count > self.max_live_tabs {
            Some(SuspendReason::TabLimit)
        } else if idle_secs > self.inactivity_timeout_secs {
            Some(SuspendReason::Timeout)
        } else {
            None
        }
    }
}
