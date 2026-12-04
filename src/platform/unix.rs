//! Linux/macOS secondary-target platform helpers.

/// Read this process's RSS from `/proc/self/status` (VmRSS).
/// On macOS this returns None for now — a `libproc`/`task_info` path can be
/// added in Phase 5 without touching callers.
#[cfg(target_os = "linux")]
pub fn current_process_working_set_bytes() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let kib: u64 = rest.trim().trim_end_matches(" kB").trim().parse().ok()?;
            return Some(kib * 1024);
        }
    }
    None
}

#[cfg(target_os = "macos")]
pub fn current_process_working_set_bytes() -> Option<u64> {
    // TODO(Phase 5): task_info(TASK_VM_INFO) → phys_footprint via libc.
    None
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn current_process_working_set_bytes() -> Option<u64> {
    None
}
