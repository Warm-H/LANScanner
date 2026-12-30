# Changelog

All notable changes to this project will be documented in this file.

## [0.9.1] - 2026-12-30

### Added

- Automatic update checking on startup and every 30 minutes in the background while the app stays open, with a persistent "Auto-check for updates" toggle and last-checked timestamp inside the update dialog.

### Fixed

- Fixed Windows self-update restart showing `\\` ("The network path was not found"): stripped the `\\?\` / `\\?\UNC\` verbatim prefix returned by `Path::canonicalize` and replaced `cmd /C start` with direct child-process launch using `--relaunch-delay 1500`, also avoiding shell parsing issues with spaces, parentheses (`LANScanner (1).exe`), or non-ASCII paths.

## [0.9.0] - 2026-12-30

### Changed

- Bumped workspace and desktop UI version to `0.9.0` for release packaging and in-app update verification.

## [0.8.0] - 2026-12-30

### Added

- Native Win32 networking backend (`GetAdaptersAddresses`, `GetIpNetTable2`, Native Wi-Fi API) replacing PowerShell and `netsh` child processes for adapter detection and neighbor cache collection.
- Pure-Rust Windows tool discovery (registry `App Paths` / `Uninstall` keys, multi-drive shallow scan, and native `.lnk` shortcut parsing) without spawning PowerShell.
- Asynchronous LAN hostname resolution (NetBIOS NBSTAT burst + reverse DNS) that enriches discovered device cards in the background after scan completion.
- Streaming port-scan findings and lightweight progress updates so online hosts and banners appear incrementally without rebuilding the full UI state on every tick.
- Portable-friendly WebView2 data directory under `Documents\LANScanner\WebView2` so launching `LANScanner.exe` no longer leaves a `LANScanner.exe.WebView2` folder next to the executable.

### Changed

- Increased scan and verification throughput: default scan concurrency raised to `512` (up to `2048`), SSH verification concurrency raised to `64`, with SSH session reuse across multiple passwords for the same username and fast-fail skipping on unreachable hosts.
- Upgraded the GitHub Releases updater with refreshed acceleration mirrors (`hk.gh-proxy.org`, `gh-proxy.org`, `v6.gh-proxy.org`, etc.), a rate-limit-free `releases.atom` feed fallback, and PE header / size / SHA-256 download validation.
- UI refinements including scan throughput rate display, color-coded latency badges, persisted preferences, and synced maximize-button state on the frameless window.

## [0.7.0] - 2026-12-30

### Added

- In-app update checker backed by GitHub Releases: a header button (with a red dot when a newer version exists), a silent startup check, a dialog with release notes, current/latest version pills, download progress, and one-click download + self-install + restart.
- Built-in GitHub acceleration mirrors (`gh-proxy.com`, `gh.ddlc.top`, `ghfast.top`, `ghproxy.net`): release metadata is fetched from all mirrors and GitHub direct in parallel (first success wins), and the executable download tries each mirror before falling back to GitHub direct. Downloads are verified by size and, when GitHub provides a digest, SHA-256. `LANScanner.exe.WebView2`-safe restart: old process exits first, then the new build starts; the previous binary is cleaned up on next launch.
- Frameless window: the native Windows titlebar/border is removed; the in-page header drags the window, double-click toggles maximize, the outer 6 px of the viewport act as resize handles, and minimize / maximize / close buttons live in the header.

## [0.6.1] - 2026-12-30

### Added

- RDP quick-connect launcher in the device drawer: starts Windows Remote Desktop (`mstsc.exe`) and passes the verified/entered username and a DPAPI-protected password through a temporary UTF-16LE `.rdp` file (cleaned up automatically). On non-Windows hosts it reports a clear "Windows only" message.

## [0.6.0] - 2026-12-29

### Added

- Application icon embedded into the executable (icon resource + window icon) and a single-file portable build under `dist/LANScanner.exe`.
- "Refresh adapters" button next to the adapter picker (manual `refresh_networks`), plus a first-paint splash so the window is never blank on startup.

### Changed

- Startup no longer blocks on adapter detection: the window paints immediately with a "syncing adapters" state while interfaces are enumerated in the background.
- Split the desktop backend into `backend.rs` plus `backend/{snapshot,demo,util}.rs` and moved pure helpers into tested functions.

### Fixed

- Username dropdown now supports multi-selecting saved credentials (toggle items, select all / clear) instead of closing after one pick.
- Host list now places recently connected and verified hosts first, followed by other SSH-reachable hosts.

### Changed

- Rebuilt the desktop UI on WebView2 (Edge): a new `crates/desktop` crate hosts an HTML/CSS/JS frontend with the existing Rust scan/SSH/credential/history backend behind a local JSON bridge.
- Windows starts WebView2 with `--no-sandbox` because the renderer sandbox fails to start on some systems (every navigation aborts with `CONNECTION_ABORTED`); the UI only renders bundled local content.

### Removed

- Legacy iced-based UI crates (`crates/app`, `crates/ui`), their unused icon assets and the iced dependency.

## [0.5.0] - 2026-12-29

### Added

- Top navigation with dedicated Scan, History and Credentials pages.
- Full-page scan history with per-scan stats (devices / SSH / verified) and quick view/delete actions.
- Full-page credential manager with saved credential list, inline password editing and RustDesk credential settings.

### Changed

- New visual language: soft lavender canvas, white surfaces, indigo-violet accent, filled inputs and a gradient scan control panel with live status.
- Results are shown as two-column host cards with status chips, latency, notes and quick actions; run logs appear as a light activity feed.
- Scan history and credential management are pages now instead of modal dialogs.

### Fixed

- Restored the help guide entry: a help button is available again in the title bar next to the language and theme toggles.
- Removed legacy dead code paths (unused message variants, duplicate handlers and helpers) and aligned the scan panel layout constants with the dropdown placement metrics.

## [0.4.0] - 2026-12-26

### Added

- Custom scan configuration: target subnet, TCP ports and concurrency (with slider) are editable in the app.
- Fast TCP port sweep with streaming progress, per-host latency and SSH banner capture.
- Multi-credential verification (comma-separated usernames/passwords) and matched credential display per host.
- New results dashboard: metrics strip (online hosts, average latency, scan progress), host list with status chips, verification filters (All / SSH / Verified / Failed) and search.
- Collapsible dark run-log console with timestamped entries.
- Scan history comparison (new / gone / changed), per-device notes and CSV export.
- Sidebar navigation (scan, verify, history, credentials, help) and device detail dialog with quick-connect launchers.
- RustDesk credential options moved into the credential manager dialog.

### Changed

- Full UI redesign: dark title bar and icon rail with a light canvas, emerald accent color and card-based scan bar / metrics / host list.
- Windows now uses an opaque window with DWM-rounded corners and shadow, fixing the whole window appearing see-through on some configurations.

### Removed

- Legacy scan and credential card widgets superseded by the new scan bar and credential dialog.

## [0.3.0] - 2026-04-28

### Added

- macOS one-click build script and app bundle packaging workflow.
- Native macOS titlebar overlay integration.
- Branded DMG packaging with staged `LANScanner.app`, `Applications` shortcut layout, and macOS icon asset generation.

### Fixed

- Improved macOS build script compilation reliability.
- Resynced macOS traffic lights after theme toggles.
- Improved support for configured or auto-discovered tool paths backed by macOS `.app` bundles.

### Known Issues

- There is no native application for MobaXterm on macOS, and no alternative application capable of quickly connecting in the MobaXterm position has been found yet.

## [0.2.0] - 2026-04-22

### Added

- Linux one-click build script (`tools/build/linux.sh`).
- Linux AppImage packaging.
- Wayland/X11 split custom chrome implementation.
- System locale detection for startup language.

### Fixed

- Removed shadows and fixed titlebar/corners on Linux.
- Restored X11 window shaping after Wayland split.
- Normalized titlebar logo font weight and offset on Linux.

### Known Issues

- The four corners of the window in Wayland cannot be rounded; only right angles are displayed.
- There is no native application for mobaxterm on Linux, and no alternative application capable of quickly connecting in the mobaxterm position has been found yet

## [0.1.0] - 2026-04-07

### Added

- Initial public open-source release of the Rust + iced LANScanner desktop application.
- Workspace structure with `crates/app`, `crates/core`, `crates/platform`, and `crates/ui`.
- LAN device discovery, SSH verification, credential management, and key handling flows.
- External launcher integration for tools such as VSCode, MobaXterm, VNC Viewer, and RustDesk.
- Windows build entrypoint under `tools/build/windows.ps1`.
