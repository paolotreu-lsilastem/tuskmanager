# AI Handoff

## Current milestone

`v0.2.3` adds persistent appearance controls for TM-017. Start with [AGENTS.md](AGENTS.md) and [ROADMAP.md](ROADMAP.md). Use Italian in conversations with the owner and English in repository files and commits.

- [src/preferences.rs](src/preferences.rs) stores appearance, update speed, startup view, always-on-top, and Details column visibility in bounded per-user JSON. Writes synchronize a temporary file before atomic replacement. Missing or invalid settings use defaults. An absolute `TUSKMANAGER_CONFIG_DIR` selects an isolated profile.
- [Settings](src/ui/settings.rs) applies Light, Dark, or Follow system immediately and restores all defaults on request. Older profiles use Follow system, with a light fallback when egui receives no platform preference. [The theme module](src/ui/theme.rs) configures egui's two palettes and supplies accents for live status, metrics, and charts.
- Details keeps Name and PID visible and moves sorting to a visible column when the previous sort column is hidden. Processes retains its own columns.
- [src/monitor.rs](src/monitor.rs) owns background sampling. High, Normal, and Low use nominal waits of 0.5, 1, and 2 seconds after collection. A speed change applies to subsequent waits. Pausing holds the visible snapshot while sampling continues.
- [Performance](src/ui/resources.rs) shows 60-second overview and per-device histories. [Charts](src/ui/chart.rs) break lines on missing values or long sample gaps. Storage uses [PDH](src/devices/windows_disks.rs) logical disk counters on Windows. [Services](src/ui/service_view.rs) displays the read-only, account-visible Win32 service inventory and links PIDs to Details.

## Verification

- WSL2 Rust 1.95 passed `cargo +1.95.0 fmt --all -- --check`, `cargo +1.95.0 clippy --locked --all-targets -- -D warnings`, and `cargo +1.95.0 test --locked` (17 tests). Regressions cover theme persistence and older profiles, repaint on explicit and simulated system theme changes, restore defaults, and 4.5:1 contrast for theme text and metric colors against panel, card, and input backgrounds.
- Windows 11 build 26300 x64 MSVC Rust 1.99 passed `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` (20 tests), and `cargo build --locked --release`. [The native smoke test](scripts/smoke-windows.ps1) passed against the release executable with a standard token and an isolated profile. UI Automation verified the appearance radio controls, restored Dark after relaunch, and restored Follow system on reset. Native keyboard editing and resizing at 144 DPI both passed. Simulated platform theme changes are covered by the deterministic UI harness. Elevated-token coverage remains open under TM-002.
- `cargo audit` passed with the three pre-existing unmaintained Linux accessibility dependency warnings for `zbus_names`, `zvariant`, and `zvariant_derive`. The lockfile changes only the application version.
- The `v0.2.2` [CI](https://github.com/paolotreu-lsilastem/tuskmanager/actions/runs/49800873320) and [release workflow](https://github.com/paolotreu-lsilastem/tuskmanager/actions/runs/49800879877) passed. The published Windows x64 ZIP was downloaded and verified with `sha256sum --check`. The `v0.2.3` milestone was prepared locally. Its release workflow starts when the owner authorizes pushing the tag.

## Resume from here

Continue `TM-002` with elevated-token desktop coverage and a repeatable comparison against Windows Task Manager. `TM-011` still needs hardware and GPU coverage. Further parity work includes more process metadata (`TM-015`), permission-checked service actions (`TM-016`), and theme and task launch controls (`TM-017`).

Working-set memory and time-based CPU usage can differ from Task Manager. Some restricted process metrics may be reported as zero by sysinfo. An SCM service PID supports read-only investigation. Any future mutation must verify the live process identity and hold a handle with the required access.

Advance the Cargo version per development cycle. Create a tag at a coherent milestone and push an approved release tag after its commit reaches `main`. Follow the [versioning procedure](CONTRIBUTING.md#versioning-and-releases).
