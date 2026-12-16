# AI Handoff

## Current milestone

`v0.2.0` adds read-only Details, Services, and per-device Performance data. Start with [AGENTS.md](AGENTS.md) and [ROADMAP.md](ROADMAP.md). Use Italian in conversations with the owner and English in repository files and commits.

- [src/monitor.rs](src/monitor.rs) owns background sampling. The UI receives the latest shared snapshot with up to 60 seconds of aggregate CPU and RAM readings. Pausing holds the visible snapshot.
- [src/ui.rs](src/ui.rs) shares search and sorting between Processes and Details. Details shows parent PID and age. `pid:123` matches an exact PID. [src/ui/service_view.rs](src/ui/service_view.rs) filters the service inventory and opens Details from a service PID.
- [src/devices.rs](src/devices.rs) computes network rates from elapsed time and counter deltas. Windows storage rates come from [PDH](src/devices/windows_disks.rs) logical disk counters. The Linux development build uses sysinfo volume counters. Unavailable rates appear as a dash.
- [src/services.rs](src/services.rs) queries the Service Control Manager with `SC_MANAGER_ENUMERATE_SERVICE` and returns account-visible Win32 services. The sampler refreshes the shared inventory every five seconds. The platform modules own Windows handles and scope their FFI exceptions locally.
- [scripts/smoke-windows.ps1](scripts/smoke-windows.ps1) drives its own app windows through Windows UI Automation. See [CONTRIBUTING.md](CONTRIBUTING.md#automate-the-windows-desktop-smoke-test).

## Verification

- WSL2 Rust 1.95 passed `cargo +1.95.0 fmt --all -- --check`, `cargo +1.95.0 clippy --locked --all-targets -- -D warnings`, and `cargo +1.95.0 test --locked` (8 tests). Tests include counter timing and reset handling, process filtering and sorting, pause behavior, and service PID navigation with synthetic data.
- Windows 11 x64 MSVC Rust 1.99 passed `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` (11 tests), and `cargo build --locked --release`. The release executable passed the standard-token desktop smoke test, including native keyboard editing, resizing at 144 DPI, Details, Services, and relaunch. Separate standard-token probes verified SCM enumeration with full and partial pages and PDH logical disk sampling after a temporary-file write.
- `cargo audit` reported three existing unmaintained Linux accessibility dependencies (`zbus_names`, `zvariant`, and `zvariant_derive`) and zero known vulnerabilities.
- The updated Dependabot branch passed Windows, Linux, and the audit before the checkout 7.0.1 update was merged. [PR #1](https://github.com/paolotreu-lsilastem/tuskmanager/pull/1)
- The previous `v0.1.2` [CI](https://github.com/paolotreu-lsilastem/tuskmanager/actions/runs/49764428624) and [release workflow](https://github.com/paolotreu-lsilastem/tuskmanager/actions/runs/49764436319) passed. The published Windows x64 ZIP was downloaded and verified with `sha256sum --check`. Follow the [latest CI runs](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/ci.yml) and [release runs](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/release.yml) for hosted validation of this milestone.

## Resume from here

Continue `TM-002` with elevated-token desktop coverage and a repeatable baseline for first usable view, sampling latency, CPU, and working-set cost. The next parity increments in `TM-011`, `TM-015`, and `TM-016` include per-device graphs, more process metadata, and permission-checked actions.

Working-set memory and time-based CPU usage can differ from Task Manager. Some restricted process metrics may be reported as zero by sysinfo. An SCM service PID supports read-only investigation. Any future mutation must verify the live process identity and hold a handle with the required access.

Advance the Cargo version per development cycle. Create a tag at a coherent milestone and push an approved release tag after its commit reaches `main`. Follow the [versioning procedure](CONTRIBUTING.md#versioning-and-releases).
