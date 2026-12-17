# AI Handoff

## Current development cycle

`0.2.7` records the [Windows diagnostics expansion study](docs/internals-expansion.md) and adds TM-023 through TM-026. `0.2.5` adds the standard-token Windows performance baseline for TM-002. The latest tagged milestone, `v0.2.4`, adds Run new task for TM-017. Start with [AGENTS.md](AGENTS.md) and [ROADMAP.md](ROADMAP.md). Use Italian in conversations with the owner and English in repository files and commits.

- The owner paused installer, Task Manager replacement, and restore development to prioritize diagnostic features. Existing `Ctrl+Shift+Esc` requirements are preserved in [TM-017](ROADMAP.md#tm-017-task-manager-replacement-and-restore).
- [benchmark-windows.ps1](scripts/benchmark-windows.ps1) times the titled window, live Processes view, idle resource use, and visibility of a temporary fixture PID. It uses isolated profiles and reports per-trial metrics and environment as JSON. [Performance baseline](docs/performance-baseline.md)
- [Run new task](src/ui/run_task.rs) separates the executable from its optional arguments, shows the launch privilege level, and reports errors or the new PID. [The Win32 boundary](src/task_launch.rs) resolves explicit executable paths and system tool names, calls `CreateProcessW` on a worker with the current token and handle inheritance disabled, and closes both returned handles. The dialog clears launch inputs on success or cancel.
- [src/preferences.rs](src/preferences.rs) stores appearance, update speed, startup view, always-on-top, and Details column visibility in bounded per-user JSON. Writes synchronize a temporary file before atomic replacement. Missing or invalid settings use defaults. An absolute `TUSKMANAGER_CONFIG_DIR` selects an isolated profile.
- [Settings](src/ui/settings.rs) applies Light, Dark, or Follow system immediately and restores all defaults on request. Older profiles use Follow system, with a light fallback when egui receives no platform preference. [The theme module](src/ui/theme.rs) configures egui's two palettes and supplies accents for live status, metrics, and charts.
- Details keeps Name and PID visible and moves sorting to a visible column when the previous sort column is hidden. Processes retains its own columns.
- [src/monitor.rs](src/monitor.rs) owns background sampling. High, Normal, and Low use nominal waits of 0.5, 1, and 2 seconds after collection. A speed change applies to subsequent waits. Pausing holds the visible snapshot while sampling continues.
- [Performance](src/ui/resources.rs) shows 60-second overview and per-device histories. [Charts](src/ui/chart.rs) break lines on missing values or long sample gaps. Storage uses [PDH](src/devices/windows_disks.rs) logical disk counters on Windows. [Services](src/ui/service_view.rs) displays the read-only, account-visible Win32 service inventory and links PIDs to Details.

## Verification

- WSL2 Rust 1.95 passed `cargo +1.95.0 fmt --all -- --check`, `cargo +1.95.0 clippy --locked --all-targets -- -D warnings`, and `cargo +1.95.0 test --locked` (17 tests).
- Windows 11 build 26300.10251 x64 MSVC Rust 1.99 passed `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` (23 tests), and `cargo build --locked --release`.
- A temporary C# fixture invoked with `powershell.exe -STA -NoProfile -NonInteractive -File` on Windows 11 build 26300.10251 passed the same standard-token checks with native x64 and WOW64 child processes. It verified a known loaded module, limited-query handle count, test-owned top-level window, window station desktop enumeration, and Restart Manager file-holder identity before and after release. [Exploratory results](docs/internals-expansion.md#exploratory-windows-results)
- `.\scripts\benchmark-windows.ps1 -Executable .\target\release\tuskmanager.exe -Iterations 5 -IdleSeconds 15` recorded five standard-token trials of `0.2.5` at 144 DPI. The useful view median was 516.4 ms and the process visibility median was 677.4 ms. Median idle CPU was 0.145% of machine capacity and median working set was 192.60 MiB. Foreground status varied across idle samples. The [baseline report](docs/performance-baseline.md#tuskmanager-025-results) records each trial and the measured executable hash.
- [The native smoke test](scripts/smoke-windows.ps1), run with `.\scripts\smoke-windows.ps1 -Executable .\target\release\tuskmanager.exe`, passed twice on `0.2.5` with a standard token and isolated profiles. It waits for enabled UI Automation controls and for the canceled launch dialog to close before reopening it. Native keyboard editing, task launch, and resizing at 144 DPI passed in both runs. Repeating the suite under an elevated token remains part of TM-002.
- In `0.2.5`, `cargo audit` passed with the three pre-existing unmaintained Linux accessibility dependency warnings for `zbus_names`, `zvariant`, and `zvariant_derive`. The lockfile changes only the application version.
- The `v0.2.2` [CI](https://github.com/paolotreu-lsilastem/tuskmanager/actions/runs/49800873320) and [release workflow](https://github.com/paolotreu-lsilastem/tuskmanager/actions/runs/49800879877) passed. The published Windows x64 ZIP was downloaded and verified with `sha256sum --check`. The `v0.2.4` milestone was prepared locally.

## Resume from here

Start `TM-023` with a read-only **Find file in use** workflow for one selected local file. Reuse Details navigation after checking PID and creation time. Use a disposable file-holder fixture for the Windows regression test, then continue with the process inspector and window view. Keep the installer and replacement work paused.

`TM-002` still needs an elevated-token desktop run and a comparable Windows Task Manager process-row probe. From the standard Windows shell on build 26300.10251, Task Manager launched a different window-owning process and exposed panes with no process rows through UI Automation. `TM-011` still needs hardware and GPU coverage. Further parity work includes process metadata (`TM-015`), permission-checked service actions (`TM-016`), and file browsing and an explicit elevation choice for Run new task (`TM-017`).

Working-set memory and time-based CPU usage can differ from Task Manager. Some restricted process metrics may be reported as zero by sysinfo. An SCM service PID supports read-only investigation. Any future mutation must verify the live process identity and hold a handle with the required access.

Advance the Cargo version per development cycle. Create a tag at a coherent milestone and push an approved release tag after its commit reaches `main`. Follow the [versioning procedure](CONTRIBUTING.md#versioning-and-releases).
