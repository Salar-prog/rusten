//! Windows-primary platform helpers (plan §Phase 1: Windows platform setup).

use std::path::Path;

use windows::core::BOOL;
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
        let ok: BOOL = GetProcessMemoryInfo(
            handle,
            &mut counters,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32,
        );
        if ok.as_bool() {
            Some(counters.WorkingSetSize as u64)
        } else {
            None
        }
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
