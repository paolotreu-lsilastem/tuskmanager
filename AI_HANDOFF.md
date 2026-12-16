# AI Handoff

## Current milestone

`v0.2.2` adds persistent preferences and configurable Details columns. Start with [AGENTS.md](AGENTS.md) and [ROADMAP.md](ROADMAP.md). Use Italian in conversations with the owner and English in repository files and commits.

- [src/preferences.rs](src/preferences.rs) stores update speed, startup view, always-on-top, and Details column visibility in bounded per-user JSON. Writes synchronize a temporary file before atomic replacement. Missing or invalid settings use defaults. An absolute `TUSKMANAGER_CONFIG_DIR` selects an isolated profile.
- [Settings](src/ui/settings.rs) changes the live window level, chooses the next startup view, configures Details columns, and restores defaults. Processes retains its own columns. Details keeps Name and PID visible and moves sorting to a visible column when the previous sort column is hidden.
- [src/monitor.rs](src/monitor.rs) owns background sampling. High, Normal, and Low use nominal waits of 0.5, 1, and 2 seconds after collection. A speed change applies to subsequent waits. Pausing holds the visible snapshot while sampling continues.
- [Performance](src/ui/resources.rs) shows 60-second overview and per-device histories. [Charts](src/ui/chart.rs) break lines on missing values or long sample gaps. Storage uses [PDH](src/devices/windows_disks.rs) logical disk counters on Windows. [Services](src/ui/service_view.rs) displays the read-only, account-visible Win32 service inventory and links PIDs to Details.

## Verification

- WSL2 Rust 1.95 passed `cargo +1.95.0 fmt --all -- --check`, `cargo +1.95.0 clippy --locked --all-targets -- -D warnings`, and `cargo +1.95.0 test --locked` (15 tests). Regressions cover atomic replacement, missing and malformed settings, and sorting after hiding the active Details column.
- Windows 11 x64 MSVC Rust 1.99 passed `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` (18 tests), and `cargo build --locked --release`. [The native smoke test](scripts/smoke-windows.ps1) passed over the release executable with a standard token and an isolated profile. It verified startup in Details, restored update speed and column visibility, the topmost window style, reset to defaults, invalid-file recovery, and resizing at 144 DPI. The final run skipped native keyboard editing because it could not verify focus. An earlier run exercised keyboard editing successfully.
- `cargo audit` passed with `serde_json` 1.0.157 and three pre-existing unmaintained Linux accessibility dependency warnings. [RustSec serde_json advisory](https://rustsec.org/advisories/RUSTSEC-2026-0650.html)
- The `v0.2.1` [CI](https://github.com/paolotreu-lsilastem/tuskmanager/actions/runs/49797962809) and [release workflow](https://github.com/paolotreu-lsilastem/tuskmanager/actions/runs/49797969772) passed. The published Windows x64 ZIP was downloaded and verified with `sha256sum --check`. Follow the [latest CI runs](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/ci.yml) and [release runs](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/release.yml) for hosted validation of this milestone.

## Resume from here

Continue `TM-002` with elevated-token desktop coverage and a repeatable comparison against Windows Task Manager. `TM-011` still needs hardware and GPU coverage. Further parity work includes more process metadata (`TM-015`), permission-checked service actions (`TM-016`), and theme and task launch controls (`TM-017`).

Working-set memory and time-based CPU usage can differ from Task Manager. Some restricted process metrics may be reported as zero by sysinfo. An SCM service PID supports read-only investigation. Any future mutation must verify the live process identity and hold a handle with the required access.

Advance the Cargo version per development cycle. Create a tag at a coherent milestone and push an approved release tag after its commit reaches `main`. Follow the [versioning procedure](CONTRIBUTING.md#versioning-and-releases).
