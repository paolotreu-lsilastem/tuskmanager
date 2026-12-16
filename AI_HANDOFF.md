# AI Handoff

## Current milestone

`v0.2.1` adds selectable device histories and session update speeds. Start with [AGENTS.md](AGENTS.md) and [ROADMAP.md](ROADMAP.md). Use Italian in conversations with the owner and English in repository files and commits.

- [src/monitor.rs](src/monitor.rs) owns background sampling. High, Normal, and Low use nominal waits of 0.5, 1, and 2 seconds after collection. A speed change applies to subsequent waits. Pausing holds the visible snapshot while sampling continues.
- Performance uses [Overview, Storage, and Network sections](src/ui/resources.rs). [src/ui/chart.rs](src/ui/chart.rs) draws timestamped series and breaks lines on missing values or long sample gaps. Both directions of a device share a scale. Dashed lines show write or send rates. Device selection uses the collector identity and falls back when a device disappears. Histories are bounded to 60 seconds and 121 frames. Device frames share their readings across snapshots.
- [src/devices.rs](src/devices.rs) computes network rates from elapsed time and counter deltas. Windows storage rates come from [PDH](src/devices/windows_disks.rs) logical disk counters. The Linux development build uses sysinfo volume counters.
- Details shows parent PID and age. `pid:123` matches an exact PID. [Services](src/ui/service_view.rs) filters the latest account-visible Win32 service inventory and opens Details from a service PID. [src/services.rs](src/services.rs) queries the Service Control Manager with `SC_MANAGER_ENUMERATE_SERVICE` every five seconds via the sampler. The platform modules own Windows handles and scope their FFI exceptions locally.

## Verification

- WSL2 Rust 1.95 passed `cargo +1.95.0 fmt --all -- --check`, `cargo +1.95.0 clippy --locked --all-targets -- -D warnings`, and `cargo +1.95.0 test --locked` (12 tests). New regressions cover history bounds, missing-point rendering, stable selection across snapshots, a frozen chart while paused, and the update-speed control.
- Windows 11 x64 MSVC Rust 1.99 passed `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` (15 tests), and `cargo build --locked --release`. [The native smoke test](scripts/smoke-windows.ps1) passed over the release executable with a standard token. It verified Storage and Network, update-speed selection, native keyboard editing, resizing at 144 DPI, Details, Services, and relaunch. Separate standard-token probes for `v0.2.0` verified SCM pagination and PDH logical disk sampling after a temporary-file write.
- The `v0.2.0` [CI](https://github.com/paolotreu-lsilastem/tuskmanager/actions/runs/49768649276) and [release workflow](https://github.com/paolotreu-lsilastem/tuskmanager/actions/runs/49768656371) passed. The published Windows x64 ZIP was downloaded and verified with `sha256sum --check`. Follow the [latest CI runs](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/ci.yml) and [release runs](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/release.yml) for hosted validation of this milestone.

## Resume from here

Continue `TM-002` with elevated-token desktop coverage and a repeatable comparison against Windows Task Manager. `TM-011` still needs hardware and GPU coverage. Further parity work includes configurable process columns (`TM-015`), permission-checked service actions (`TM-016`), and persistent settings (`TM-017`).

Working-set memory and time-based CPU usage can differ from Task Manager. Some restricted process metrics may be reported as zero by sysinfo. An SCM service PID supports read-only investigation. Any future mutation must verify the live process identity and hold a handle with the required access.

Advance the Cargo version per development cycle. Create a tag at a coherent milestone and push an approved release tag after its commit reaches `main`. Follow the [versioning procedure](CONTRIBUTING.md#versioning-and-releases).
