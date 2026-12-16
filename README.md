# TuskManager

[![Tests and builds](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/ci.yml/badge.svg?branch=main&event=push)](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/ci.yml)
[![Windows release](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/release.yml/badge.svg)](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/release.yml)

TuskManager is a Rust desktop task manager for Windows 11. The project aims to cover the workflows of Windows Task Manager and then improve responsiveness, stability, and day-to-day usability. The interface has its own visual design and follows familiar processes and performance concepts.

The initial development version, `0.1.0`, introduced a live process list with search and sortable columns, CPU and physical memory charts, and pause and resume controls. Press `Ctrl+F` to focus the process search from either view. Process actions, automatic launch integration, and other Task Manager workflows are tracked in the [roadmap](ROADMAP.md).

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
- [Contributing](CONTRIBUTING.md) covers development, tests, and commits.
- [AI handoff](AI_HANDOFF.md) and [agent instructions](AGENTS.md) support continuity across AI sessions and models.
- [Security policy](SECURITY.md) explains how to report a vulnerability.

TuskManager is available under the [MIT License](LICENSE).
