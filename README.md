# zen-rust-browser

A lightweight, fast web browser written in [Rust](https://www.rust-lang.org), inspired by
[Zen Browser](https://zen-browser.app). Its defining feature: **background tabs are
automatically suspended** — their WebView is destroyed after a screenshot capture, so
each idle tab costs ~0 % CPU and a few MB instead of tens to hundreds.

- **Primary target:** Windows (native WebView2 backend)
- **Secondary:** Linux / macOS (iced shell with a cross-platform backend seam)

## Goals

| Target | Value |
|---|---|
| Total RAM with 15 open tabs | **< 200 MB** (only 1–3 live WebViews) |
| Suspended tab cost | **~0 % CPU, < 5 MB each** |
| Restore of a suspended tab | **< 1 s, same URL** |
| Essentials (★ pinned) tabs | Never auto-suspended |

## Features

Zen-inspired UI, built on [iced](https://iced.rs) 0.13:

- **Vertical tab sidebar** with workspaces, active-tab indicator, and a status line
  (`live N/M · ram NN %`).
- **Compact Mode** (`Ctrl+S`): sidebar + nav bar auto-hide; hovering the left screen
  edge slides the sidebar back in (hysteresis-protected edge-hover).
- **Essentials** (★ / ☆): pin a tab; the suspension policy always skips it.
- **Workspaces**: logical tab grouping (Work, Personal, …), persisted in the session.
- **Suspension engine**: LRU policy (inactivity timeout · max live tabs · system RAM
  pressure). Suspension = *destroy the WebView* after a native screenshot capture
  (WebView2 `CapturePreview`); restoring re-loads the saved URL/scroll position.
- **Glance previews**: each suspended tab carries a PNG thumbnail; the preview overlay
  renders it (screenshot pipeline complete; the overlay's UI trigger lands with the
  keyboard-shortcuts work — see `ROADMAP.md`).
- **Split view**: pane tracking + protection from auto-suspension; side-by-side
  rendering is the next UI milestone.
- **Session persistence**: save/restore tabs + workspaces (TOML, via 💾); restored
  tabs start suspended except the active one — zero WebView cost on startup.
- **Config**: TOML config under the per-user app data dir, with sane defaults
  (300 s inactivity, 3 live tabs, 80 % RAM threshold).

## Architecture

```
src/
├── main.rs                iced app entry; startup task (Windows HWND fetch);
│                          silent-failure diagnostics (panic/startup log next to exe)
├── app/
│   ├── mod.rs             iced view/update/theme/subscription; Zen UI (nav bar,
│   │                      sidebar, workspaces, essentials, Glance overlay, compact)
│   ├── state.rs           AppState, Message, history/split/compact/Glance state,
│   │                      webview load/drop/capture, event handling, unit tests
│   ├── config.rs          TOML config (Ui / Suspension / Backend) with serde defaults
│   └── session.rs         TOML session save/restore (session.toml)
├── tab/
│   ├── state.rs           Tab model: Live / Suspended(Snapshot), TabKind (Essential)
│   ├── manager.rs         Lifecycle: open/close/activate/suspend + policy enforcement
│   └── workspace.rs       Workspace manager
├── suspension/
│   ├── policy.rs          SuspensionPolicy (timeout / live cap / RAM threshold)
│   └── monitor.rs         ResourceMonitor (sysinfo, cached)
├── ui/
│   └── webview_host.rs   WebBackend trait + NoopBackend (the cross-platform seam)
└── platform/
    ├── windows.rs         WebViewPool: raw WebView2 COM (load/drop/capture/memory)
    └── unix.rs           Linux memory probes (/proc)
```

Key decisions (rationale in `HANDOVER.md` §5):

- Suspension destroys the WebView — a hidden WebView still holds its memory.
- Screenshots are captured *before* teardown, using native `CapturePreview`
  (avoids GPU-compositing blank frames of GDI grabs).
- One rendering seam (`WebBackend`): WebView2 pool on Windows
  (feature `win-webview2`), `NoopBackend` elsewhere.

## Building

### Native Windows (primary)

```powershell
# Prereq: Rust stable + WebView2 Evergreen runtime (ships with Windows 11)
cargo build --release --features win-webview2
# Run:
target\x86_64-pc-windows-msvc\release\zen-rust-browser.exe
```

When distributing the exe, **`WebView2Loader.dll` must sit next to it** — the
cross-built exe imports it per-arch and Windows system directories don't provide it.

### Docker cross-build from Linux/WSL (how release zips are produced)

```bash
docker build -f build/Dockerfile.win -t zen-browser-winbuild .
docker run --rm -u $(id -u):$(id -g) -v "$PWD":/src -w /src zen-browser-winbuild \
  cargo build --release --target x86_64-pc-windows-gnu --features win-webview2
```

Artifact: `target/x86_64-pc-windows-gnu/release/zen-rust-browser.exe`. Package it
together with `WebView2Loader.dll` and the testing guide into `dist/`
(`dist/` is gitignored — build it locally).

### Linux

```bash
cargo build            # no webview feature: shell + NoopBackend (webview area is a
                       # placeholder); useful for UI work and layout regression checks
cargo test             # 13+ unit tests (suspension, config, session, compact mode)
```

## Configuration

`%APPDATA%\zen-rust-browser\config.toml` on Windows (falls back to `config.toml`
next to the exe):

```toml
[suspension]
inactivity_timeout_secs = 300   # suspend idle tabs after 5 min
max_live_tabs = 3               # cap on simultaneously live WebViews
memory_threshold_percent = 80   # force suspension under system RAM pressure

[ui]
compact_mode_enabled = true
sidebar_default_visible = true
```

Sessions live in `session.toml` in the same directory.

## Testing

- **Unit:** `cargo test` (suspension policy, compact-mode hysteresis, config/session
  roundtrip).
- **Windows runtime validation:** see **`TESTING.md`** — a step-by-step guide with a
  15-tab RAM benchmark, Essentials exemption, session persistence, and a report
  template. The current Windows test build is packaged in `dist/` (zip) — rebuild
  with the Docker cross-build above if needed.

## Documentation map

| Doc | Purpose |
|---|---|
| [`ROADMAP.md`](ROADMAP.md) | Plan/roadmap: phases, what's done, what's next |
| [`HANDOVER.md`](HANDOVER.md) | Build-state handover: architecture decisions, gotchas |
| [`TESTING.md`](TESTING.md) | Windows 11 runtime test procedure + report template |
| [`CLAUDE.md`](CLAUDE.md) | Claude Code / MCP tooling configuration for this repo |

## Status

v0.1.0-dev — core shell, suspension engine, WebView2 embedding, screenshot capture,
session persistence, and startup diagnostics are in place. Outstanding work (keyboard
shortcuts, Glance trigger, split-view rendering, dead-code cleanup, Linux rendering
backend) is tracked in `ROADMAP.md`.

## License

[MIT](LICENSE)
