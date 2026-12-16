# Architecture

TuskManager is a Rust desktop application using eframe and egui for the interface and sysinfo for the initial local collector. Windows 11 x64 is the primary target. The collector and display logic can also be exercised under Linux in development.

## Sampling and display

The collector in [src/monitor.rs](../src/monitor.rs) owns the system sampling state on a background thread. It refreshes CPU, physical memory, and process information, allowing at least one second between samples for CPU counters to accumulate. It publishes only the latest snapshot and signals the UI that data is available. The snapshot contains the process records and up to 60 seconds of CPU and memory readings.

Search and sort operate on process records in the current snapshot. The table shows machine-wide CPU percentage for a process and working memory in binary units. The collector needs two samples to calculate CPU activity. A paused view holds the visible information until updates resume. [sysinfo process metrics](https://docs.rs/sysinfo/latest/x86_64-pc-windows-msvc/sysinfo/struct.Process.html)

The collector sanitizes control and bidirectional formatting characters in process labels before display. The app uses system fonts on demand for text beyond the bundled font's coverage. Represent missing and inaccessible information explicitly when collectors can distinguish those states. APIs and privileges can affect both the available rows and available fields. Keep chart and table logic deterministic with fixed input samples.

## Windows actions and privileges

The first slice uses the caller's Windows token and performs read-only collection. Future Windows-specific actions should use documented APIs and keep handle acquisition, permission decisions, and error mapping at the Windows boundary. Use an owned handle and verify the process identity, including its creation time when available, before acting so PID reuse cannot redirect an operation. Model access denied, process exited, and unsupported operation as distinct user-visible outcomes where Windows exposes them.

Any elevation flow requires an explicit user request. Review the design for each privileged action, including the required access mask and the lifecycle of the relevant handle. Keep application state and untrusted process metadata out of privileged command construction.

## Release evolution

Add resource collectors behind the same view data boundary as the existing sampler where the lifecycle and data ownership match. Retain the ability to exercise individual views with synthetic snapshots. Increase complexity only where Windows feature parity or measured cost justifies it.

Remote monitoring is tracked separately in [TM-030](../ROADMAP.md#future-releases). Its design will assess supported Windows remote APIs and a cooperating TuskManager instance against the same security and deployment requirements.
