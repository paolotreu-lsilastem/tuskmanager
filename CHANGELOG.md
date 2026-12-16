# Changelog

User-facing changes are grouped by development milestone. The package version follows [Semantic Versioning](https://semver.org/).

## Unreleased

- Add a Windows benchmark for startup, idle CPU and memory, and the time it takes a newly launched process to appear in the UI.

## 0.2.4 (2026-12-16)

- Add **Run new task** on Windows. Enter a full `.exe` path or a system tool name and supply optional Windows command-line arguments separately.
- Show the current launch privileges, report errors in the dialog, and display the PID when Windows starts the process. Launching keeps the monitor responsive and uses TuskManager's existing Windows token.

## 0.2.3 (2026-12-16)

- Add Light, Dark, and Follow system appearance options in Settings. Changes apply immediately and the selected mode is restored on launch.
- Use theme-aware colors for tables, search fields, metrics, and charts. Existing settings without a theme use Follow system, which falls back to Light if the platform provides no preference.

## 0.2.2 (2026-12-16)

- Add persistent per-user preferences for the update speed, startup view, and always-on-top window mode.
- Let users choose the CPU, Memory, Parent PID, and Started columns in Details. Name and PID stay visible, and the sort resets to a visible column when needed.
- Save settings with atomic file replacement, recover from malformed settings with defaults, and provide a Restore Defaults action.

## 0.2.1 (2026-12-16)

- Add selectable 60-second read/write and receive/send charts for individual volumes and interfaces. Keep the two rates on a common scale and show gaps when samples are unavailable.
- Split Performance into Overview, Storage, and Network sections and keep device selection stable as rows update.
- Add High, Normal, and Low update speeds. Pause continues to freeze the displayed snapshot and charts.

## 0.2.0 (2026-12-16)

- Add Details with parent PIDs, process age, and exact `pid:` searches.
- Add a searchable, read-only Windows service inventory with state and links to the associated PID in Details.
- Expand Performance with logical CPU meters, per-volume read and write rates, and per-interface receive and send rates. Show unavailable counters as a dash.
- Extend the native smoke test to cover the new views, keyboard input, resizing, and relaunch.

## 0.1.2 (2026-12-16)

- Resolve the full Git tag reference when verifying the commit before publishing a GitHub Release from an annotated tag.

## 0.1.1 (2026-12-16)

- Build portable Windows x64 ZIP packages with SHA-256 checksums in CI and publish them to GitHub Releases from new version tags after the checks pass.
- Add CI and release status badges and a download link to the README.
- Install the Wayland development libraries required by Linux CI.

## 0.1.0 (2026-12-16)

- Start the Windows 11 desktop monitor with a live process list, name and PID search, column sorting, and a `Ctrl+F` search shortcut.
- Display CPU and physical memory usage and the last 60 seconds of samples. Pause and resume the display while keeping the collector warm.
- Establish reproducible builds, automated checks, and project documentation for contributors and AI handoffs.
