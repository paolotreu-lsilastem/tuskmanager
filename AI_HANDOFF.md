# AI Handoff

## Current milestone

`v0.1.2` corrects annotated tag resolution in the Windows release pipeline added in `v0.1.1`. Start with [AGENTS.md](AGENTS.md), then pick up the recorded work in [ROADMAP.md](ROADMAP.md). Use Italian in conversations with the owner and English in repository files and commits.

- [src/main.rs](src/main.rs) starts the native window and uses the caller's Windows token.
- [src/monitor.rs](src/monitor.rs) samples CPU, RAM, and processes on a worker, publishes the newest snapshot, and keeps up to 60 seconds of readings.
- [src/ui.rs](src/ui.rs) owns the views, filter, sort, charts, and display pause state. The navigation rail shows the package version directly from Cargo.
- [scripts/smoke-windows.ps1](scripts/smoke-windows.ps1) drives a fresh instance through Windows UI Automation. Follow the commands in [CONTRIBUTING.md](CONTRIBUTING.md#automate-the-windows-desktop-smoke-test).
- [.github/workflows/ci.yml](.github/workflows/ci.yml) runs the Windows and Linux checks and audit. It packages Windows x64 builds on `main` and matching tags using [scripts/package-windows.ps1](scripts/package-windows.ps1). The [release workflow](.github/workflows/release.yml) reuses CI and publishes the resulting ZIP and checksum from a new version tag on `main` after verification.

## Verification

- WSL2 Debian and Rust 1.99.0 passed `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked` (4 tests), and `cargo build --locked`. The WSLg X11 smoke check found the running app's visible 1120 × 760 window using software OpenGL.
- Windows 11 x64 26H2 build 26300.10251 and native MSVC Rust 1.99.0 passed `cargo build --locked`, `cargo test --locked` (4 tests), and the Windows UI Automation smoke test against the debug executable with a standard token. The script checked live data, PID sort and search, pause and resume, navigation, and clean exit. Windows PowerShell ran the reviewed script from a local temporary directory because `RemoteSigned` classified the WSL share as remote.
- `cargo audit` 0.23.0 reported no known vulnerabilities in the lockfile. It reported three unmaintained transitive packages from the Linux accessibility stack. `cargo tree --locked --target x86_64-pc-windows-msvc` confirmed that those packages are outside the Windows target dependency graph. [zbus_names advisory](https://rustsec.org/advisories/RUSTSEC-2026-0371.html), [zvariant advisory](https://rustsec.org/advisories/RUSTSEC-2026-0370.html), [zvariant_derive advisory](https://rustsec.org/advisories/RUSTSEC-2026-0372.html)
- The pre-pipeline GitHub run passed Windows tests, the Windows release build, and the audit on `main`. Linux failed because `wayland-client.pc` was unavailable. The updated CI installs `libwayland-dev` alongside its Fontconfig dependency. [Original CI run](https://github.com/paolotreu-lsilastem/tuskmanager/actions/runs/49761335973)
- For `v0.1.1`, `actionlint .github/workflows/ci.yml .github/workflows/release.yml` passed with actionlint 1.7.12. A local shell test with a mock GitHub CLI verified that the publish step passes both assets, marks `0.x.y` releases as prereleases, and stops on a checksum mismatch or moved tag. Hosted outcomes are recorded in [CI](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/ci.yml) and [Windows release runs](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/release.yml).
- WSL2 passed `cargo +1.95.0 fmt --all -- --check`, `cargo +1.95.0 clippy --locked --all-targets -- -D warnings`, and `cargo +1.95.0 test --locked` (4 tests) for `v0.1.1`.
- Windows 11 x64 with native MSVC Rust 1.99.0 passed `cargo build --locked --release` and `cargo test --locked` (4 tests) for `v0.1.1`. The packaging script produced the expected ZIP and checksum, and `sha256sum --check` verified the archive. The extracted Windows x64 GUI executable passed the standard-token Windows UI Automation smoke test.
- The first `v0.1.1` tag run was superseded after a read-only API check returned HTTP 422 for `commits/tags/v0.1.1`. `gh api repos/paolotreu-lsilastem/tuskmanager/commits/refs/tags/v0.1.1 --jq .sha` resolved the annotated tag to the expected commit. The publishing step now uses the full `GITHUB_REF`, and the pushed `v0.1.1` tag retains its original commit. [Original tag run](https://github.com/paolotreu-lsilastem/tuskmanager/actions/runs/49763840038)
- For `v0.1.2`, actionlint, WSL Rust 1.95 formatting, Clippy, and all four tests passed. Native MSVC Rust 1.99 passed the release build and four tests. The extracted ZIP executable passed the Windows UI Automation smoke test, and `sha256sum --check` passed. The mock publish step verified that the API received the full ref and that the release command retained the prerelease flag.
- The elevated desktop case remains part of `TM-002`.

## Resume from here

Continue with `TM-002`. Extend the Windows regression suite to exercise relaunch, standard and administrator tokens, and scaling. Measure startup to first usable data, sampling latency, and CPU and working-set cost using repeatable workloads on the same machine as Windows Task Manager. Record the Windows build and conditions alongside measurements.

The initial process memory value is the working set supplied by sysinfo. CPU values require samples across an interval and can differ from Task Manager's utilization accounting. Missing or restricted process data may be represented by the underlying collector as zero. Preserve that limitation in any comparison and address it when implementing the parity collectors.

The owner delegates local tag grouping and authorizes public releases. Advance the Cargo package version for each development cycle and create a matching local tag at coherent milestones. Push an approved release tag only after its commit reaches `main`. Follow the [versioning procedure](CONTRIBUTING.md#versioning-and-releases) when resuming work.
