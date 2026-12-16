# Windows performance baseline

This benchmark records TuskManager behavior on an interactive Windows desktop for [TM-002 and TM-020](../ROADMAP.md). Run it from Windows PowerShell with a native release executable and leave the desktop undisturbed through the run.

```powershell
cargo build --locked --release
.\scripts\benchmark-windows.ps1 -Executable .\target\release\tuskmanager.exe -Iterations 5 -IdleSeconds 15
```

[The benchmark script](../scripts/benchmark-windows.ps1) writes JSON to standard output. It includes the executable SHA-256, Windows build, CPU model and logical processor count, usable RAM, launch privileges, window size and DPI, and every trial. Each trial starts a fresh process with a temporary settings directory and the default Processes view and Normal update speed. The script starts and closes its own instances. An executable built earlier can be measured by passing its path to the same script on the same desktop.

| Metric | Measurement |
| --- | --- |
| Main window | Time from the launch request until the process exposes the titled TuskManager window. |
| Useful view | Time from the launch request until UI Automation sees the process table's PID column header and Live status. |
| Idle CPU | Increase in total process CPU time during the idle window, divided by elapsed time and logical processor count. The percentage uses total machine CPU capacity. |
| Idle memory | Mean of once-per-second working-set and private-memory readings during the idle window. The working set measures resident physical memory. Private memory measures allocation that the process cannot share with other processes. |
| Process visibility | Time from launching a temporary sleeping executable until its PID appears in the filtered Processes view. This includes launch, collection, rendering, and UI Automation polling. |

The idle window starts after two seconds of settling and records foreground status at each sample. It uses no synthetic CPU load. The visibility probe starts after the idle window. Its launch delay varies by trial to avoid testing the same point in the refresh cycle every time. The nominal UI Automation polling interval is 25 ms. Timing includes query time and OS scheduling, and startup trials do not flush OS caches. Record medians and ranges with the environment and foreground counts before comparing versions. [Process CPU time](https://learn.microsoft.com/en-us/dotnet/api/system.diagnostics.process.totalprocessortime?view=netframework-4.8.1), [Working set](https://learn.microsoft.com/en-us/dotnet/api/system.diagnostics.process.workingset64), [Private memory](https://learn.microsoft.com/en-us/dotnet/api/system.diagnostics.process.privatememorysize64)

## TuskManager 0.2.5 results

Measured on 2026-12-16 UTC with Windows 11 build 26300.10251, an AMD Ryzen AI 9 HX 370 with 24 logical processors, and 97,577 MiB of usable RAM. The x64 release binary was built with MSVC Rust 1.99 and ran with a standard token. The window measured 1702 × 1196 physical pixels at 144 DPI. Executable SHA-256 `3d9014edb0f0d18596270c226f88e4d537ac6c953b01368cab228e1840814b7b`.

| Trial | Main window (ms) | Useful view (ms) | Visibility (ms) | Idle duration (s) | Idle CPU (%) | Mean working set (MiB) | Mean private memory (MiB) | Foreground samples |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 | 273.4 | 510.7 | 250.8 | 15.250 | 0.085 | 189.13 | 219.35 | 15/15 |
| 2 | 271.0 | 523.8 | 142.2 | 15.194 | 0.189 | 193.63 | 221.04 | 12/15 |
| 3 | 272.2 | 554.9 | 964.2 | 15.242 | 0.196 | 199.37 | 220.48 | 3/15 |
| 4 | 296.7 | 516.4 | 792.4 | 15.240 | 0.137 | 192.60 | 219.10 | 6/15 |
| 5 | 297.5 | 489.1 | 677.4 | 15.233 | 0.145 | 192.36 | 219.03 | 3/15 |
| Median | 273.4 | 516.4 | 677.4 | 15.240 | 0.145 | 192.60 | 219.35 | |

TuskManager was in the foreground for 39 of 75 idle samples. Use a matched foreground state for CPU and memory comparisons. Process visibility ranged from 142.2 to 964.2 ms across the staggered probe launches.

## Windows Task Manager comparison

The Windows Task Manager probe on build 26300.10251 exposed container panes only through UI Automation from the standard-token shell. A comparable useful-view and process-visibility measurement needs a runner that can observe Task Manager's process rows. The comparison and elevated-token baseline remain open.
