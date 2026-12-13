# ROADMAP — zen-rust-browser

Plan document kept in-repo so the project's direction survives handovers.
Supersedes the original out-of-repo plan (Claude Code plan file
`i-want-to-create-enumerated-dove.md`, 2026-12-08). Last updated: 2026-12-13.

## Vision

A good, lightweight, fast web browser in Rust that **automatically pauses
background tabs** and does not burn RAM or CPU beyond a few open tabs.
Features are based on Zen Browser; **Windows is the primary target**,
Linux/macOS secondary.

Targets (acceptance, to be proven on a Windows machine):

- **< 200 MB total RAM with 15 open tabs** (only 1–3 live WebViews)
- **Suspended tabs: ~0 % CPU, < 5 MB each**
- Essentials (★) tabs never auto-suspend
- Suspended tab restores in **< 1 s** at the same URL

## Zen feature mapping (as implemented)

| Zen feature | Rust implementation | Status |
|---|---|---|
| Vertical tab sidebar | iced vertical `Column` sidebar, toggleable | ✅ in `app/mod.rs::view` |
| Compact Mode | Auto-hide sidebar/nav on `Ctrl+S`; left-edge hover reveals (hysteresis) | ✅ |
| Essentials (pinned) | `TabKind::Essential`, exempted from suspension policy | ✅ unit-tested |
| Workspaces | `WorkspaceManager` (per-workspace tabs), persisted | ✅ |
| Split View | `SplitState` tracks/protects panes from suspension | ⚠️ state only — side-by-side rendering is the biggest remaining UI piece |
| Glance (quick peek) | Screenshot captured pre-suspend (`CapturePreview` → PNG on `Snapshot`) | ⚠️ pipeline complete; overlay trigger not yet UI-wired |
| Auto-tab suspension | `TabState::Suspended(Snapshot)`; LRU policy: inactivity / live-cap / RAM pressure | ✅ engine + policy; runtime numbers unvalidated |

## Phases

### Phase 1 — Core shell & platform setup ✅ (with the caveat below)
Cargo project, iced 0.13 app shell, vertical sidebar, suspension engine,
config (TOML) and session persistence (TOML, `session.toml`), Docker Windows cross-build
tooling.
*Deviation from the original plan:* WebView2 embedding (`c3b9df4`) landed
after this phase as part of "embed the webview, then validate the Windows
build" — done and cross-checked.

### Phase 2 — Zen UI ✅
Vertical tabs, Compact Mode, Workspaces, Essentials all in the iced shell.

### Phase 3 — Suspension system ✅ (engine)
`TabState` machine, `ResourceMonitor` (sysinfo, `/proc` on Linux),
suspend = WebView destroy after native screenshot capture, instant restore.
*Open:* acceptance numbers still need a Windows 11 run (TESTING.md T1).

### Phase 4 — Advanced Zen features (in progress)
- [ ] Split View multi-pane rendering
- [ ] Glance trigger (UI + keyboard) — overlay exists; `StartGlance` never dispatched
- [ ] **Keyboard shortcuts**: Ctrl+T / Ctrl+L / Ctrl+W / Glance
      (only `Ctrl+S` is wired today)
- [ ] Docs pass: **this ROADMAP.md + README.md + HANDOVER update** (done
      2026-12-13)

### Phase 5 — Cross-platform & optimization (pending)
- [ ] Glance screenshot fallback on non-Windows builds (Linux: offscreen
      render or image-omitted card — undecided)
- [ ] Linux/macOS rendering backend via the `WebBackend` seam
      (`NoopBackend` today; the original plan's Servo/`iced_servo` option
      was dropped — wry/WebView2 on Windows + a webkit seam on Unix)
- [ ] Memory/CPU profiling on Windows to verify the < 200 MB target
- [ ] Release hardening (already: `lto = "fat"`, `codegen-units = 1`,
      `panic = "abort"`, `strip = true`)

### Final — Cleanup
- [ ] Dead-code pass: 19 Windows-gated + ~18 Linux warnings
      (`WebBackend::resize`/`close`, `GlanceSource::Shortcut`,
      `CompactModeState::reveal`, `SplitState::is_active`, unused imports
      in `suspension/mod.rs` + `tab/mod.rs`, …)
- [ ] Docs update after cleanup (second pass)

## Fixed work order (user-set, 2026-12-13)

> "we will first embed the webview, then validate the windows build, then do
> other work such as keyboard shortcuts, glance view on non-windows builds,
> and docs, and lastly deadcode cleanup followed by another docs update.
> work on webview only for now"

Status against that order:

1. ✅ **Embed the webview** — `c3b9df4` (native WebView2 in the iced content area)
2. ⚠️ **Validate the Windows build** — compiles + now *starts* on Windows
   (cosmic-text panic fixed in `85af24f`); the 15-tab acceptance run on the
   user's Win11 box is the remaining gate. Test build: newest `dist/` zip
   (see `TESTING.md` / `dist/DIAG.md` checklist).
3. ⏳ Keyboard shortcuts / Glance on non-Windows / docs → **docs half done
   now (this commit)**; shortcuts + Glance-fallback next
4. ⏳ Dead-code cleanup + final docs update

## Verification plan

Per `TESTING.md`: T0 smoke, T1 15-tab RAM benchmark (the core target),
T1b restore, T2 Essentials exemption, T3 session persistence, T4 config
knobs, T5 split view + Glance N/A. Host-side loop for layout/text
regressions: `DISPLAY=:0 cargo run` on Linux — the cosmic-text panic was
caught this way (Windows round-trips aren't needed for layout fixes).

## Changelog (in-repo)

| Date | Entry |
|---|---|
| 2026-12-08 | Original plan authored (out-of-repo plan file) |
| 2026-12-09 | Phases 1–3 done; Glance capture pipeline; handover written |
| 2026-12-10 | WebView2 embedding (`c3b9df4`), Windows type-check repair, Docker cross-build, TESTING.md |
| 2026-12-13 | Diagnostics, WebView2Loader packaging, cosmic-text panic root-caused & fixed (`85af24f`), this ROADMAP + README + LICENSE added, HANDOVER/TESTING refreshed |
