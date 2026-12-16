# AI Handoff

## Current milestone

`v0.1.0` establishes the repository and a read-only desktop monitor for Windows 11 x64. Start with [AGENTS.md](AGENTS.md), then pick up the recorded work in [ROADMAP.md](ROADMAP.md). Use Italian in conversations with the owner and English in repository files and commits.

- [src/main.rs](src/main.rs) starts the native window and uses the caller's Windows token.
- [src/monitor.rs](src/monitor.rs) samples CPU, RAM, and processes on a worker, publishes the newest snapshot, and keeps up to 60 seconds of readings.
- [src/ui.rs](src/ui.rs) owns the views, filter, sort, charts, and display pause state. The navigation rail shows the package version directly from Cargo.
- [scripts/smoke-windows.ps1](scripts/smoke-windows.ps1) drives a fresh instance through Windows UI Automation. Follow the commands in [CONTRIBUTING.md](CONTRIBUTING.md#automate-the-windows-desktop-smoke-test).

## Verification

- WSL2 Debian and Rust 1.99.0 passed `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` (4 tests), and `cargo build --locked`. The WSLg X11 smoke check found the running app's visible 1120 × 760 window using software OpenGL.
- Windows 11 x64 26H2 build 26300.10251 and native MSVC Rust 1.99.0 passed `cargo build --locked`, `cargo test --locked` (4 tests), and the Windows UI Automation smoke test against the debug executable with a standard token. The script checked live data, PID sort and search, pause and resume, navigation, and clean exit. Windows PowerShell ran the reviewed script from a local temporary directory because `RemoteSigned` classified the WSL share as remote.
- `cargo audit` 0.23.0 reported no known vulnerabilities in the lockfile. It reported three unmaintained transitive packages from the Linux accessibility stack. `cargo tree --locked --target x86_64-pc-windows-msvc` confirmed that those packages are outside the Windows target dependency graph. [zbus_names advisory](https://rustsec.org/advisories/RUSTSEC-2026-0371.html), [zvariant advisory](https://rustsec.org/advisories/RUSTSEC-2026-0370.html), [zvariant_derive advisory](https://rustsec.org/advisories/RUSTSEC-2026-0372.html)
- The elevated desktop case, the hosted CI jobs, and the release-profile build remain to be verified. Local results used Rust 1.99.0. CI is configured to exercise the declared minimum toolchain, Rust 1.95.0.

## Resume from here

Continue with `TM-002`. Extend the Windows regression suite to exercise relaunch, standard and administrator tokens, and scaling. Measure startup to first usable data, sampling latency, and CPU and working-set cost using repeatable workloads on the same machine as Windows Task Manager. Record the Windows build and conditions alongside measurements.

The initial process memory value is the working set supplied by sysinfo. CPU values require samples across an interval and can differ from Task Manager's utilization accounting. Missing or restricted process data may be represented by the underlying collector as zero. Preserve that limitation in any comparison and address it when implementing the parity collectors.

The owner delegates local tag grouping. Advance the Cargo package version for each development cycle and create a matching local tag at coherent milestones. Follow the [versioning procedure](CONTRIBUTING.md#versioning-and-releases) when resuming work.
