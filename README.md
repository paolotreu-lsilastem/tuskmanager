# TuskManager

[![Tests and builds](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/ci.yml/badge.svg?branch=main&event=push)](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/ci.yml)
[![Windows release](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/release.yml/badge.svg)](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/release.yml)

TuskManager is a Rust desktop task manager for Windows 11. The project aims to cover the workflows of Windows Task Manager and then improve responsiveness, stability, and day-to-day usability. The interface has its own visual design and follows familiar processes and performance concepts.

- **Processes and Details** show live CPU and working-set memory, with search, sorting, parent PIDs, and process age.
- **Performance** shows 60-second CPU and memory charts, logical processor usage, and selectable history for each volume and network interface.
- **Services** lists Windows services visible to the current account, with state and a PID link to Details.
- **Settings** remembers update speed, the startup view, always-on-top, and visible Details columns. Choose a light or dark appearance or follow the system setting.

Press `Ctrl+F` to focus search. Set **Update speed** in the sidebar and use **Pause updates** to inspect a frozen snapshot. Process and service controls are tracked in the [roadmap](ROADMAP.md).

On Windows, choose **Run new task** to start a program. Enter the full `.exe` path or a Windows system tool name such as `notepad`. Use the separate **Arguments** field for options, with quotes around arguments that contain spaces. System tool names resolve in the Windows system directory. The dialog shows the privileges that the task will inherit.

## Download

Get the Windows 11 x64 ZIP and its SHA-256 checksum from [GitHub Releases](https://github.com/paolotreu-lsilastem/tuskmanager/releases). Extract the ZIP and open `tuskmanager.exe`. Versions before 1.0 are published as prereleases.

## Run from source

Use Rust 1.95 or newer for Windows with the MSVC toolchain and Windows SDK. The initial target is Windows 11 x64. [Rust Windows setup](https://rust-lang.github.io/rustup/installation/windows.html)

Run the following in a Windows shell from the checkout.

```powershell
cargo run --locked
```

The app starts with the privileges of the launching user. Windows can limit what a standard user can read about protected processes. Use [the contribution guide](CONTRIBUTING.md) to set up validation from WSL and Windows.

## Project resources

- [Roadmap](ROADMAP.md) lists the parity baseline, acceptance criteria, and later work.
- [Changelog](CHANGELOG.md) records changes grouped by tagged milestone.
- [Architecture](docs/architecture.md) describes the collector, desktop UI, and planned Windows privilege boundaries.
- [Windows performance baseline](docs/performance-baseline.md) records repeatable startup, idle resource use, and process visibility measurements.
- [Contributing](CONTRIBUTING.md) covers development, tests, and commits.
- [AI handoff](AI_HANDOFF.md) and [agent instructions](AGENTS.md) support continuity across AI sessions and models.
- [Security policy](SECURITY.md) explains how to report a vulnerability.

TuskManager is available under the [MIT License](LICENSE).
