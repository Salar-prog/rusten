# HANDOVER — zen-rust-browser (build state as of 2026-12-09)

Pause/resume doc. Written after the **Glance screenshot-capture** work:
`cargo check` is green (18 dead-code warnings, 0 errors), and the Windows
WebView2 pool with native `CapturePreview` is wired end-to-end. The binary
compiles; it cannot be *run* on this dev box (WSL2 Linux — the WebView2
path is Windows-only, verified check-only).

Supersedes the 2026-12-08 handover in the git history — that version's
§2/§4 described a pre-compilation state (dead trait API in `main.rs`,
"known defects to fix FIRST"). Everything in those sections was fixed in
commits `0fe925a` and `17ead9e`.

## 1. What we're building

User's verbatim goal:

> "i want to create a good lightweight, and fast web browser that automatically pauses background tabs, and does not eat ram or memory or even cpu more than a few open tabs. i want it built in rust"

Amendment:

> "i would love it if you base the features on zen browser, and the primary target OS is windows for this project, and secondary Linux/macOS"

- **Approved plan:** `/home/a/.claude/plans/i-want-to-create-enumerated-dove.md`
- **Git history (3 commits on `main`):**
  - `667e120` feat: scaffold zen-inspired browser with tab suspension engine
  - `0fe925a` feat: wire iced app shell (nav bar, sidebar, compact mode, Glance overlay)
  - `17ead9e` feat: WebView2 pool wiring and session persistence

Acceptance targets (plan), still to be proven on a Windows machine:

| Check | Target | Status |
|---|---|---|
| 15 tabs open | total RAM **< 200 MB** (only 1–3 live WebViews) | ⏳ untested |
| Suspended tab cost | **0% CPU**, **< 5 MB** each | ⏳ untested |
| Essentials | never auto-suspend, even under memory pressure | ✅ unit-tested |
| `cargo check` (host, Linux) | clean | ✅ green (18 warnings, 0 errors) |
| Windows target check | clean | ⚠️ `cargo check --features win-webview2` not possible from Linux; pool code reviewed against windows 0.58 + webview2-com 0.33 docs |

---

## 2. Build state (verified 2026-12-09)

- `cargo check` → **0 errors, 18 warnings** (all dead-code: unused trait
  methods `WebBackend::resize`/`close`, `GlanceSource::Shortcut`,
  `CompactModeState::reveal`, `SplitState::is_active`, etc.)
- `cargo test` → **13/13 pass** (`tab::manager` suspension tests,
  `app::state` compact-mode/history/split-fill tests, `app::config` /
  `app::session` TOML roundtrip tests).

`src/main.rs` is **done** — it uses the iced 0.13 functional builder API:

```rust
fn main() -> iced::Result {
    iced::application(title, update, view)
        .subscription(subscription)
        .theme(theme)
        .run_with(|| (AppState::init(Flags::load()), startup_task()))
}
```

The `startup_task()` grabs the oldest window's HWND on
Windows + `win-webview2` and routes it through
`Message::WindowHandleReady(Option<*mut c_void>)` so the WebView2 pool can
attach; on every other build it's `Task::none()`. The dead-trait-API
problem (`Browser::run(Flags::load())`) from the earlier draft was fixed in
`0fe925a`. Do not re-introduce it.

### iced 0.13.1 API realities (still true)
- Functional builder only, no `Application` trait. `Task`, not `Command`.
- No widget shortcut API: Ctrl+S handled inside `event::listen_with`
  (`Message::IcedEvent` → `AppState::apply_event`).
- `image::Handle::from_bytes(png)` for Glance previews (iced `image` feature).
- Glance overlay = plain `stack![main_layout, glance_card]` — `layered_stack`
  not needed.

---

## 3. File inventory (current — all present, all compiling)

```
src/
├── main.rs              ✅ functional builder + startup_task (HWND fetch)
├── app/
│   ├── mod.rs           ✅ title/update/view/theme/subscription; SuspendTab
│   │                      & Tick both: capture → attach_screenshot → webview_drop;
│   │                      Zen UI (nav bar, vertical sidebar, workspaces,
│   │                      essentials ★/☆, Glance overlay, compact mode) lives here
│   ├── state.rs         ✅ AppState, Message, TabHistory, SplitState/SplitLayout,
│   │                      CompactModeState (edge-hover hysteresis),
│   │                      GlanceState/GlanceSource, webview_load/drop/capture
│   │                      (cfg-gated no-ops off Windows), normalize_input,
│   │                      sync_address, apply_event, status_line + unit tests
│   ├── config.rs        ✅ TOML Config (Ui/Suspension/Backend sections), serde defaults
│   └── session.rs       ✅ JSON session save/load — tabs come back suspended
├── tab/
│   ├── mod.rs           ✅ re-exports
│   ├── state.rs         ✅ Tab, TabKind, TabState::Live{last_active}/Suspended(Snapshot),
│   │                      Snapshot{url,title,scroll,screenshot_preview,…},
│   │                      Tab::attach_screenshot / suspend / resume / idle
│   ├── manager.rs       ✅ TabManager: open/close/activate/suspend,
│   │                      enforce_suspension_policy (LRU; skips active, Essentials,
│   │                      protected split-view panes) + tests
│   └── workspace.rs     ✅ WorkspaceManager (active workspace + per-workspace tabs)
├── suspension/
│   ├── mod.rs           ✅
│   ├── policy.rs        ✅ SuspensionPolicy (300 s / 3 live tabs / 80 % RAM),
│   │                      SuspendReason, SuspendOutcome
│   └── monitor.rs       ✅ ResourceMonitor (sysinfo, 1.5 s cache), SystemPressure
├── ui/
│   ├── mod.rs           ✅ pub mod webview_host
│   └── webview_host.rs  ✅ trait WebBackend + NoopBackend (cross-platform seam)
└── platform/
    ├── mod.rs           ✅ dispatch + process_working_set_bytes + runtime probe
    ├── windows.rs       ✅ WebViewPool (raw WebView2 COM via webview2-com):
    │                      load/drop, memory-level sampling,
    │                      capture() → PNG bytes via ICoreWebView2::CapturePreview
    └── unix.rs          ✅ /proc/self/status VmRSS
```

Note: the plan's Phase 5 UI file split (`ui/sidebar.rs`, `compact_bar.rs`,
`split_view.rs`, `glance.rs`) was **folded into `src/app/mod.rs::view`** —
there are no separate UI files; only `webview_host.rs` was kept under `ui/`.
That is a deliberate, accepted simplification.

---

## 4. Glance screenshot pipeline (recent work)

1. `Message::SuspendTab(id)` and `Message::Tick` (auto-suspend) both call,
   in order: `state.webview_capture(id)` → `state.tabs.attach_screenshot(id, shot)`
   → `state.webview_drop(id)`. **Capture must precede drop.**
2. `webview_capture` is cfg-gated: Windows + `win-webview2` →
   `WebViewPool::capture(id)` (`ICoreWebView2::CapturePreview`, one-field
   `CapturePreviewCompletedHandler`, PNG read back through `SHCreateMemStream`
   + `Win32_com::IStream`); every other build → `None` (Glance falls back to
   the "screenshot unavailable" card).
3. `Snapshot.screenshot_preview: Option<Vec<u8>>` is stored on suspended tabs;
   `view()` renders it via `image::Handle::from_bytes` + `image::viewer`,
   wrapped in a `button` (viewer has no `on_press` of its own) for
   click-to-restore.
4. **E0502 pattern in `Tick`:** collect the `Vec<TabId>` of suspended tabs
   from `enforce_suspension_policy` *before* the per-tab capture/drop loop
   mutates `state.tabs` — don't hold the iterator while mutating.
5. `attach_screenshot` is a no-op unless the tab is `Suspended`, so calling
   it after `suspend()` returns `Some(Outcome)` is the only valid order.

---

## 5. Architecture decisions (don't re-litigate)

1. **Suspension = destroying the WebView.** A hidden WebView keeps its
   memory; only teardown frees RAM. `Tab::resume()`/activation returns the
   url via `Activation::Restored { url }` so the caller re-creates the surface.
2. **Auto-suspend skips** the active tab, `TabKind::Essential`, and protected
   split-view panes (`SplitState::protected_panes()` → policy's `protected` arg).
3. **Single rendering seam.** `ui::webview_host::WebBackend` for the
   cross-platform NoopBackend path; the real Windows pool
   (`platform::windows::WebViewPool`) is a `!Send` field on `AppState`
   (UI thread only, never crosses a `Task`).
4. **Config:** TOML via `directories::ProjectDirs`, serde defaults
   (`app/config.rs`); session persistence is JSON (`app/session.rs`), not SQLite.
5. **Native `CapturePreview` over GDI BitBlt** for screenshots — avoids the
   blank-white GPU compositing problem of window DC grabs.

---

## 6. Environment gotchas (each cost a retry)

- **Fact-Forcing Gate hook** blocks the first `Write` into a new directory /
  file: state the calling files/lines, that no existing file serves the
  purpose, and the verbatim user instruction — in the *same turn* as the
  Write. Reads don't count as searches; only Glob/Grep/LS/shell do.
- **`permissions.blockReadsOutsideWorkingDirectories`** blocks `Read` of the
  cargo registry; Bash `grep`/`sed` works instead. Registry path:
  `/home/a/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/`.
- Dev box is WSL2 Linux; the Windows target is **check-only, run impossible**.
- **Secrets:** `.env` holds GITHUB_TOKEN / CONTEXT7_API_KEY / MYSQL_* /
  POSTGRES_URL. Never commit `.env`, `credentials.json`,
  `.claude/settings.local.json` (user's standing rule; `.gitignore` covers
  the `.env*` variants).
- `wry` is optional behind `win-webview2 = ["dep:wry"]` — plain
  `cargo check` on Linux never links wry/webkit.
- `cargo test` can look hung in this environment (long link step); give it
  a generous timeout before assuming a problem.

---

## 7. What's left, in order

1. **Runtime validation on a Windows 11 box** — the *type-check* is done
   (`65f4fa3`, `cargo check --features win-webview2` exits clean), and a
   runnable cross-build now exists:
   - Rebuild artifact: `docker build -f build/Dockerfile.win -t
     zen-browser-winbuild .` then `docker run --rm -u $(id -u):$(id -g) -v
     "$PWD":/src -w /src zen-browser-winbuild cargo build --release --target
     x86_64-pc-windows-gnu --features win-webview2`.
   - Ship: `target/x86_64-pc-windows-gnu/release/zen-rust-browser.exe`
     (≈11 MB, unsigned) → `dist/` zip.
   - Test procedure + report template: **`TESTING.md`** (15-tab RAM
     benchmark, Essentials, session persistence, Compact Mode, Glance
     N/A).
2. **Split View multi-pane rendering** — the single embedded WebView is
   done (`c3b9df4`); `SplitState` still only tracks/protects panes, the
   side-by-side panes aren't drawn yet. Biggest remaining UI piece.
3. **Glance on non-Windows builds:** `webview_capture` returns `None`; the
   overlay degrades to a "screenshot unavailable" card. A Linux fallback
   (offscreen render or omit-the-image) is undecided. Glance also has no
   UI trigger yet (`StartGlance` is never dispatched — T5 in TESTING.md).
4. **Keyboard shortcuts:** only Ctrl+S (compact toggle) is wired through
   `shortcut()`. Ctrl+T / Ctrl+L / Ctrl+W / Glance shortcut are stubbed in
   comments.
5. **Cleanup:** the 19 Windows-gated dead-code warnings
   (`WebBackend::resize`/`close`, `GlanceSource::Shortcut`,
   `CompactModeState::reveal`, `SplitState::is_active`, unused imports in
   `suspension/mod.rs` + `tab/mod.rs`, …) followed by another docs update.
6. **README.md / config.toml examples** still missing from the plan's
   Phase 1 list.
