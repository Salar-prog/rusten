//! System resource monitor feeding the suspension policy (plan §Phase 3:
//! `ResourceMonitor` using sysinfo + Windows memory APIs).

use std::time::{Duration, Instant};

use sysinfo::{MemoryRefreshKind, RefreshKind, System};

use crate::platform;

/// One sample of how much of the machine's RAM is committed.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemPressure {
    /// Percent of total RAM in use (0..=100).
    pub ram_used_percent: f32,
    pub total_ram_bytes: u64,
    pub available_ram_bytes: u64,
    /// This process's own working set / RSS, where the platform exposes it.
    pub process_ram_bytes: Option<u64>,
}

/// Samples system memory through `sysinfo`, plus the platform-specific
/// per-process counter. Results are cached for `min_interval` because the
/// whole point of this browser is not wasting resources on its own upkeep.
pub struct ResourceMonitor {
    system: System,
    last: SystemPressure,
    last_sampled: Option<Instant>,
    min_interval: Duration,
}

impl Default for ResourceMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl ResourceMonitor {
    pub fn new() -> Self {
        Self {
            system: System::new_with_specifics(
                RefreshKind::new().with_memory(MemoryRefreshKind::everything()),
            ),
            last: SystemPressure::default(),
            last_sampled: None,
            min_interval: Duration::from_millis(1500),
        }
    }

    /// Current pressure; refreshes only if the cache went stale.
    pub fn pressure(&mut self) -> SystemPressure {
        let stale = match self.last_sampled {
            Some(at) => at.elapsed() >= self.min_interval,
            None => true,
        };
        if stale {
            self.system.refresh_memory();
            let total = self.system.total_memory();
            let used = self.system.used_memory();
            let ram_used_percent = if total > 0 {
                (used as f64 / total as f64 * 100.0) as f32
            } else {
                0.0
            };
            self.last = SystemPressure {
                ram_used_percent,
                total_ram_bytes: total,
                available_ram_bytes: total.saturating_sub(used),
                process_ram_bytes: platform::process_working_set_bytes(),
            };
            self.last_sampled = Some(Instant::now());
        }
        self.last
    }
}
