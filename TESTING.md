# Windows 11 Testing Guide — zen-rust-browser

Build under test: **`zen-rust-browser.exe`** (release, x86_64, WebView2 backend),
cross-compiled via `build/Dockerfile.win` on the WSL box. The current shipped
build is **`dist/zen-rust-browser-windows-diag4.zip`** (commit `85af24f` —
includes the cosmic-text startup-panic fix) plus **`DIAG.md`** in the zip,
whose 9-item checklist is a superset of this guide. Fill in the report
template at the bottom as you go.

---

## 1. Getting the binary onto the machine

1. On the WSL box the artifact lands in `dist/`:
   `zen-rust-browser-windows-x86_64.zip` (exe + **`WebView2Loader.dll`** + this guide).
2. From WSL, browse it in Windows Explorer via
   `\\wsl.localhost\<distro-name>\home\a\projects\development\gui\browser\dist`
   and copy the zip to the Windows machine (simplest path).
3. Unzip into e.g. `C:\zen-test\` **keeping the three files in the same
   folder** — `zen-rust-browser.exe`, `WebView2Loader.dll` and `TESTING.md`
   must all sit together. The loader DLL is a hard runtime dependency (see
   §2); if you split them apart the exe will not start.

## 2. Prerequisites

| Requirement | Check |
|---|---|
| Windows 11 x64 | (given) |
| **`WebView2Loader.dll` present next to the exe** | The cross-built exe imports `WebView2Loader.dll` (wry links it statically per-arch — it is **not** in the Windows system directories). The zip ships it; confirm `WebView2Loader.dll` sits in the same folder as `zen-rust-browser.exe`. Missing it → the app exits instantly with a DLL-load error. |
| WebView2 Evergreen runtime | PowerShell: `Test-Path "$env:ProgramFiles(x86)\Microsoft\EdgeWebView\Application"` must be `True` (ships with Win11 by default). If missing: install `MicrosoftEdgeWebView2RuntimeX64.exe` from microsoft.com. This is the actual rendering engine; the loader DLL above just locates it. |
| SmartScreen | The exe is unsigned → Windows may show *Windows protected your PC*. Click **More info → Run**. |
| No other browsers open | For the RAM benchmark (T1), close Chrome/Edge/Firefox so Task Manager numbers reflect only this app and its WebView2 helper processes. |

## 3. Where the app stores data

On first launch the app creates (after pressing 💾 once, so the files exist):

```
C:\Users\<you>\AppData\Roaming\zen-rust-browser\
├── config.toml      # ui / suspension / backend settings
├── session.toml     # saved tabs + workspaces (💾 button)
└── webview-data\    # WebView2 user-data / session-persistence dir
```

If the Roaming dir can't be used it falls back to `config.toml` next to the
exe.

## 4. Test procedure

### T0 — Smoke (2 min)
1. Launch `zen-rust-browser.exe`.
2. **Pass**: window opens, iced shell renders (nav bar + sidebar), a live tab
   is active, no crash. Status line (bottom of sidebar) shows
   `live 1/1 · ram NN%`.
3. Type a URL in the address bar, press **Enter** → the page loads in the
   native WebView content area. Click **◀ / ▶ / ⌂** to navigate.
4. Press **Ctrl+S** → sidebar + nav bar hide (Compact Mode). Move the mouse to
   the very left edge of the screen (< 10 px) → sidebar slides back in.
   Press Ctrl+S again → sidebar pins visible.

### T1 — 15-tab memory benchmark (the core target, ~10 min)
Targets: **< 200 MB total RAM** with **≤ 3 live WebViews**; suspended tabs
**~0 % CPU, < 5 MB each**.

1. Close the app and all other browsers. In Task Manager, expand the
   `zen-rust-browser` entry: WebView2 runs as separate
   `msedgewebview2` helper processes — the number you care about is the
   **sum of the whole process tree**.
2. Launch the app. Open **15 tabs** with the **+ New Tab** button in the
   sidebar, then give each tab a *distinct heavy* URL so WebViews can't
   share resources:

   ```
   1  https://www.wikipedia.org           2  https://www.reddit.com
   3  https://news.ycombinator.com        4  https://www.youtube.com
   5  https://en.wikipedia.org/wiki/Main_Page
   6  https://www.mozilla.org             7  https://developer.mozilla.org
   8  https://github.com                  9  https://stackoverflow.com
   10 https://www.bbc.com               11 https://www.theguardian.com
   12 https://www.ted.com               13 https://archive.org
   14 https://www.ebay.com              15 https://www.amazon.com
   ```

   Open each one, let it finish loading, then the next — don't bulk-open.
3. **Immediately after tab 15**: the status line should read near
   `live 3/15` — the `max_live_tabs = 3` cap fires on the 1-second policy
   tick and the oldest idle background tabs suspend automatically
   (WebView destroyed after a screenshot capture; a ⏸ badge appears on
   suspended rows in the sidebar).
4. Wait 60 s, then read in Task Manager:
   - **Total** memory of the `zen-rust-browser` tree (main + all helpers).
   - Per-helper CPU column (should be idle).
5. **Pass**: total < 200 MB, live count ≤ 3, ≥ 12 tabs showing ⏸, and
   suspended tabs show **0 % CPU** (a suspended tab has no live WebView, so
   its helper process no longer exists).
6. **Restore test**: click a ⏸ suspended tab in the sidebar. It should
   return **within a second** on the same URL; live count stays capped at 3
   (an older idle tab re-suspends to make room).

> Note: each *live* WebView2 helper has a baseline (~30–60 MB). The target is
> only achievable if 12+ of the 15 tabs are actually suspended — check the
> ⏸ count before judging the RAM number.

### T2 — Essentials never suspend (3 min)
1. Open a tab (e.g. reddit). Click the **☆** next to it in the sidebar → it
   becomes **★**.
2. Open more tabs until the essential one is no longer the newest, then let
   it idle past the 300 s timeout (or push the system over the 80 % RAM
   threshold).
3. **Pass**: the ★ tab still shows **no ⏸ badge** — Essentials are skipped
   by the suspension policy.

### T3 — Session persistence (3 min)
1. With 15 tabs open (mixed live/suspended, one ★), press the **💾** button.
   Status bar shows "Session saved."
2. Close the app completely. Relaunch.
3. **Pass**: all 15 tabs reappear in their workspaces; the previously-active
   tab is active again; **every restored tab starts suspended except the
   active one** (zero WebView cost on startup; the active tab is primed once
   the window handle is ready). `session.toml` exists next to `config.toml`.

### T4 — Suspension knobs (optional, 2 min)
Edit `config.toml`:

```toml
[suspension]
inactivity_timeout_secs = 30
max_live_tabs = 2
```

Relaunch, open 5 tabs, wait ~45 s → the three oldest idle tabs show ⏸ within
seconds and restore fast. (Quickest way to watch suspension fire without a
5-minute wait.)

### T5 — Split view & Glance (3 min)
1. Click **🗔 Split** in the nav bar repeatedly → cycles split layouts; the
   live panes show real WebViews side by side.
2. **Glance**: the preview overlay is **not yet UI-wired in this build** —
   `StartGlance` exists but nothing dispatches it yet. Report "N/A — not
   wired", not a fail. What *is* testable here: suspended tabs had a
   screenshot captured before their WebView was destroyed (the ⏸ path proves
   capture ran). The glance trigger lands with the keyboard-shortcuts work.

## 5. Known limitations (expect these, don't report as bugs)

- **Silent release exit with no window at all** → two log files are written
  next to the exe by the release build (`a30218d`):
  `zen-rust-browser-panic.log` (panic hook) and
  `zen-rust-browser-startup.log` (`run()` failure). Check both in the exe's
  folder *before* guessing — they are the first thing to send back.
- **Ctrl+S** is the only keyboard shortcut today; Ctrl+T/L/W are planned.
- Glance overlay not yet triggerable (T5.2).
- **Instant exit / "The application was unable to start correctly"** =
  `WebView2Loader.dll` not in the exe's folder. Fix: put it next to
  `zen-rust-browser.exe` (the zip has it). This is the loader DLL, distinct
  from the Evergreen runtime engine.
- **Blank tab area but the shell opens fine** = the Evergreen *runtime*
  (the actual WebView2 engine) is missing. Install
  `MicrosoftEdgeWebView2RuntimeX64.exe`. The loader DLL alone is not enough.
- WebView2 cross-compiled binaries can show minor font/scrollbar quirks —
  note anything odd for the follow-up.

## 6. Report template

Copy this block, fill it in, send it back (or save as
`test-report-YYYY-MM-DD.md` in the repo).

```markdown
# Test Report — zen-rust-browser (build: <date>)
Machine: Win11 x64, RAM: ___ GB, WebView2 runtime: ___
Date: ___

## Results
| ID  | Test | Target | Observed | Pass? |
|-----|------|--------|----------|-------|
| T0  | Smoke + nav + Compact (Ctrl+S, edge-hover) | shell renders; pages load; compact hides/reveals |  |  |
| T1  | 15 tabs → auto-suspend | <200 MB total; ≤3 live; ⏸ on ≥12 tabs; 0 % CPU | total: ___ MB, live: ___, suspended: ___ |  |
| T1b | Restore a suspended tab | back in <1 s, same URL |  |  |
| T2  | Essentials exempt | ★ tab never ⏸ under cap/timeout pressure |  |  |
| T3  | Session save/restore | 15 tabs + workspaces restored; only active tab live |  |  |
| T4  | Config knobs honored | timeout=30 s / cap=2 fires |  |  |
| T5  | Split view | panes show live WebViews |  |  |
| T5b | Glance | N/A (not wired) |  | n/a |

## Notes / anomalies
-

## Screenshots (Task Manager tree + status line)
-
```
