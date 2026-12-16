# Architecture

TuskManager is a Rust desktop application using eframe and egui for the interface and sysinfo for the initial local collector. Windows 11 x64 is the primary target. The collector and display logic can also be exercised under Linux in development.

## Sampling and display

The collector in [src/monitor.rs](../src/monitor.rs) owns system sampling on a background thread. It waits 500 ms, one second, or two seconds after each sample, subject to the backend minimum CPU update interval. A speed change applies to subsequent waits. The worker publishes the latest snapshot and signals the UI. Each history has a 60-second window and a hard limit of 121 samples. Recent device frames are shared across snapshots.

Search and sort operate on process records in the current snapshot. The tables show CPU as a share of total logical processor capacity and working-set memory in binary units. Details adds the parent PID and age from process start data. The collector needs two samples to calculate CPU activity. A paused view holds the visible snapshot until updates resume. [sysinfo process metrics](https://docs.rs/sysinfo/latest/x86_64-pc-windows-msvc/sysinfo/struct.Process.html)

[src/devices.rs](../src/devices.rs) derives interface throughput from counter deltas divided by elapsed time. Windows storage rates come from logical disk counters accessed through PDH. Linux development builds use sysinfo disk counters. The dashboard displays rates in bytes per second using binary units. It associates histories with collector identities and uses the same axis for both directions of the selected device. Missing samples break the corresponding line. Device selection persists while the device is present and falls back to the first available row if it disappears.

The collector sanitizes control and bidirectional formatting characters in process labels before display. The app uses system fonts on demand for text beyond the bundled font's coverage. Represent missing and inaccessible information explicitly when collectors can distinguish those states. APIs and privileges can affect both the available rows and available fields. Keep chart and table logic deterministic with fixed input samples.

## Windows actions and privileges

The app uses the caller's Windows token and performs read-only collection. [src/services.rs](../src/services.rs) refreshes account-visible Win32 services every five seconds through the Service Control Manager with `SC_MANAGER_ENUMERATE_SERVICE`. A service PID opens an investigation view filtered by that PID. Future Windows-specific actions should keep handle acquisition, permission decisions, and error mapping at the Windows boundary. Use an owned handle and verify the process identity, including its creation time when available, before acting so PID reuse cannot redirect an operation. Model access denied, process exited, and unsupported operation as distinct user-visible outcomes where Windows exposes them. [Service access rights](https://learn.microsoft.com/en-us/windows/win32/services/service-security-and-access-rights)

Any elevation flow requires an explicit user request. Review the design for each privileged action, including the required access mask and the lifecycle of the relevant handle. Keep application state and untrusted process metadata out of privileged command construction.

[src/task_launch.rs](../src/task_launch.rs) accepts full Windows executable paths and resolves bare system tool names with `GetSystemDirectoryW`. `CreateProcessW` receives the executable as a separate application name, a bounded UTF-16 command line, and the executable's directory as the working directory. Arguments are passed verbatim after the quoted executable. Windows applies the current process token, and the call disables handle inheritance. Input stays in the dialog for edits after an error and is discarded on cancel or successful creation. A short-lived worker performs the launch and returns the PID or error to the dialog. [CreateProcessW](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-createprocessw), [GetSystemDirectoryW](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-getsystemdirectoryw)

### Planned Task Manager integration

The [TM-017 replacement workflow](../ROADMAP.md#tm-017-task-manager-replacement-and-restore) targets Windows' existing Task Manager launch path so its keyboard shortcut works even when TuskManager is closed. Keep elevated writes in a narrowly scoped install or recovery operation. An administrator-protected install path gives the integration a stable executable across updates. Settings should report observed system state, including third-party replacement and missing installation, independently of per-user preferences. The restore action must work outside the desktop app and preserve configuration that the installer does not own.

## Preferences

[src/preferences.rs](../src/preferences.rs) stores only UI preferences in a bounded JSON file. Windows uses `%LOCALAPPDATA%\TuskManager\settings.json`. Linux uses `$XDG_CONFIG_HOME/tuskmanager/settings.json` or `$HOME/.config/tuskmanager/settings.json`. An absolute `TUSKMANAGER_CONFIG_DIR` overrides the per-user configuration directory for an isolated profile.

The app loads preferences once on launch and saves when a user changes a preference or restores defaults. A missing file starts with defaults. Invalid files also load defaults and leave the original file in place until the user saves a preference. Writes synchronize a temporary file in the same directory and then replace the previous file atomically. Concurrent saves each produce a complete file and the last successful save takes effect on the next launch. [Atomic file replacement](https://docs.rs/tempfile/latest/tempfile/struct.NamedTempFile.html#method.persist)

[src/ui/theme.rs](../src/ui/theme.rs) configures egui's two palettes. Surfaces, chart labels, and metric accents use the active palette. Follow system is the default and uses the platform theme events received by egui, with a light fallback. The selected mode is saved with the other preferences.

## Release evolution

Add resource collectors behind the same view data boundary as the existing sampler where the lifecycle and data ownership match. Retain the ability to exercise individual views with synthetic snapshots. Increase complexity only where Windows feature parity or measured cost justifies it.

Remote monitoring is tracked separately in [TM-030](../ROADMAP.md#future-releases). Its design will assess supported Windows remote APIs and a cooperating TuskManager instance against the same security and deployment requirements.
