# Roadmap

The minimum release target is functional parity with Windows Task Manager on Windows 11. The implementation uses a distinct interface and stays runnable under both standard and elevated Windows tokens. The owner prioritizes issues and feature changes. Keep item IDs stable so issues, commits, and handoffs can reference them.

Use `Planned`, `In progress`, `Blocked`, and `Done` for status. Mark an item done when its acceptance criteria are met and the handoff records the applicable verification.

## Foundation

| ID | Status | Work | Acceptance criteria |
| --- | --- | --- | --- |
| TM-001 | Done | Bootstrap the repository and a read-only desktop slice | The app builds, shows a searchable and sortable process list, displays live CPU and physical memory history, and supports pausing and resuming updates. Repository instructions, changelog, and handoff cover the slice and its verification. |
| TM-002 | In progress | Establish the Windows regression and performance baseline | Extend the automated Windows smoke test with native keyboard use, scaling, and relaunch. Verify the suite with standard and elevated tokens. Record time to first useful view, CPU and memory overhead, sample latency, and test environment. |
| TM-003 | Done | Automate Windows build distribution | CI checks Windows and Linux, audits the lockfile, and packages Windows x64 builds on `main`. A new matching version tag reuses the checks and publishes the package and checksum. The README links to workflow status and downloads. |

TM-002 now includes a repeatable [standard-token TuskManager baseline](docs/performance-baseline.md). Elevated-token measurements and the comparison with Windows Task Manager remain open.

## Windows Task Manager parity

Review the parity inventory against the Windows 11 builds under test. Record any OS- or hardware-dependent actions, visible states, and permission requirements before accepting each item. Microsoft's overview provides the starting inventory. [Windows Task Manager features](https://support.microsoft.com/en-us/accessibility/windows/use-a-screen-reader-to-navigate-windows-support-tools)

| ID | Status | Work | Acceptance criteria |
| --- | --- | --- | --- |
| TM-010 | Planned | Processes | Group applications and background processes. Show available CPU, memory, disk, network, GPU, and power metrics with clear units and unavailable states. Provide supported process actions, navigation to details, and regression coverage for list updates and stable selection. |
| TM-011 | In progress | Performance | Show system and per-device CPU, memory, storage, network, and GPU metrics and graphs where Windows exposes them. Validate units, refresh rates, and behavior on varying hardware configurations. |
| TM-012 | Planned | App history | Show supported historical resource metrics, account scope, and reset behavior. Verify persistence, reset semantics, and handling of unavailable history on supported builds. |
| TM-013 | Planned | Startup apps | List startup entries with status and impact where available. Verify that enabling and disabling entries preserves the correct item identity and respects Windows permissions. |
| TM-014 | Planned | Users | List sessions and their processes and metrics. Validate supported session actions with standard and elevated tokens, including denied operations. |
| TM-015 | In progress | Details | Provide process metadata, configurable columns, and the baseline actions supported by Windows, including process tree termination, priority, affinity, wait-chain analysis, and dump creation. Validate stale process identity, access errors, and sensitive output handling. |
| TM-016 | In progress | Services | List services and states, link them to processes, and expose supported start, stop, and restart actions. Verify asynchronous state transitions and report standard and elevated access outcomes. |
| TM-017 | In progress | Shell and settings | Cover run-new-task, update speed, always-on-top, theme, startup view, and related settings. Validate safe launch semantics, undo for any opt-in replacement integration, and recovery from invalid persisted settings. |
| TM-018 | Planned | Interaction and accessibility parity | Verify keyboard navigation, shortcuts, accessible names, screen reader behavior, scaling, high contrast, and a responsive layout. Automate the workflows that Windows accessibility APIs can expose. |
| TM-019 | Planned | Parity release | Complete an evidence-backed workflow matrix across supported Windows configurations, with standard and elevated behavior. Produce documented, reproducible release artifacts from the matching version tag and a security, dependency, accessibility, and regression review. |

TM-017 covers persisted update speed, startup view, always-on-top, appearance, and direct executable launch with the current token as of `v0.2.4`. File browsing, an explicit administrator launch choice, and opt-in replacement integration remain open. Windows contrast themes are tracked under TM-018.

### TM-017 Task Manager replacement and restore

Installer, replacement, and restore development is paused while Windows diagnostic features advance.

- Add **Replace Windows Task Manager** and **Restore Windows Task Manager** in Settings. Show the current integration state, explain that the change applies to the whole PC, and request administrator privileges only for enabling or restoring it.
- With replacement active, `Ctrl+Shift+Esc` opens TuskManager even when it is closed. After restoration, the same shortcut opens Windows Task Manager. Verify both transitions on Windows 11 with standard-user and administrator sessions. Windows owns the shortcut, and Microsoft documents the same behavior for the optional Sysinternals Process Explorer replacement. [Windows keyboard shortcuts](https://support.microsoft.com/en-us/accessibility/windows/keyboard-shortcuts-in-windows), [Microsoft Press on Process Explorer](https://download.microsoft.com/download/7/3/8/7381E0E8-CE72-4366-9849-13B2BAFBBA3C/Microsoft_Press_ebook_Windows_10_Tools_8.5x11.pdf#page=108)
- Require an installed executable at a stable path protected from writes by standard users. Preserve an existing third-party configuration and report conflicts. Keep a recovery entry point outside the app so restoration works when TuskManager cannot start. Verify failed activation, canceled elevation, repeated operations, upgrade, and uninstall in an isolated Windows environment.

## Performance and usability improvements

| ID | Status | Work | Acceptance criteria |
| --- | --- | --- | --- |
| TM-020 | Planned | Improve startup, sampling, and responsiveness | Compare native Task Manager and TuskManager on the same machine and workloads. Publish repeatable measurements with variance for startup, idle overhead, update cost, and interaction latency. Turn representative metrics into regression checks once thresholds are established. |
| TM-021 | Planned | Improve investigation workflows | Use evidence from common task-manager workflows to improve filtering, navigation, and readability while preserving keyboard and screen reader access. |
| TM-022 | Planned | Harden long-running usage | Verify sustained sampling, window and device changes, and sleep and resume. Measure resource growth and add regression coverage where failures can be reproduced. |

## Windows diagnostics expansion

Start with read-only local workflows that add practical diagnostic depth. The [expansion study](docs/internals-expansion.md) records the available APIs, observed coverage, and proposed order.

| ID | Status | Work | Acceptance criteria |
| --- | --- | --- | --- |
| TM-023 | Planned | Find file in use | Select a local file, list consumers reported by Windows, and link verified process identities to Details. Distinguish an empty result from an unavailable query. Verify a file held and released by a disposable fixture. |
| TM-024 | Planned | Process Inspector | List and filter a selected process's loaded modules. Show its handle count where Windows grants query access. Verify lifetime and access errors, same-architecture and WOW64 behavior, and responsiveness under refresh. |
| TM-025 | Planned | Windows and desktops | List inspectable top-level windows and link their owner to Details. Validate window lifetime, titles, and accessible desktop context. Verify Win32 and Task View desktop coverage individually before exposing it. |
| TM-026 | Planned | Broader handle and module search | Establish whether named-handle inspection has a stable, read-only provider and useful coverage. Evaluate bounded search across processes for loaded modules. Document permissions, incomplete results, and resource overhead before committing to a provider. |

## Future releases

| ID | Status | Work | Acceptance criteria |
| --- | --- | --- | --- |
| TM-030 | Planned | Evaluate remote monitoring | Compare supported Windows remote management APIs, a cooperating TuskManager instance, and a combination of both. Evaluate authentication, authorization, transport protection, permissions, network reachability, privacy, auditability, deployment, and Windows edition support. Obtain the owner's decision before implementation. Start any approved implementation with read-only telemetry. |
| TM-031 | Planned | Evaluate native Windows ARM64 support | Build and verify the core workflows on ARM64 hardware or a suitable Windows runner before declaring the target supported. |
