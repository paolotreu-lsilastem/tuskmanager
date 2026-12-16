# Contributing

TuskManager targets Windows 11. Keep repository content and commit messages in English. See [AGENTS.md](AGENTS.md) for the AI development cycle and [ROADMAP.md](ROADMAP.md) for acceptance criteria.

## Build and check

Install stable Rust and the appropriate system build tools. The current minimum Rust version is 1.95. Use the committed Cargo lockfile for reproducible checks. From the repository root, run these checks on Windows and in WSL as available.

```text
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

GitHub Actions runs these checks on branch pushes and pull requests with the minimum supported Rust toolchain. It also builds the Windows release binary and runs the RustSec audit against the committed lockfile. Successful Windows builds on `main` provide a ZIP and SHA-256 checksum in the workflow run's artifacts. [CI runs](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/ci.yml), [RustSec Advisory Database](https://rustsec.org/)

Run the app from a native Windows shell to exercise live Windows collection and window behavior.

```powershell
cargo run --locked
```

WSL can run development checks and exercise the Linux desktop build through WSLg. On Debian or Ubuntu, the build uses `pkg-config`, `libfontconfig-dev`, and `libwayland-dev`. To test the Windows app from a WSL-based workflow, use a Windows Rust installation through a Windows shell or Windows CI. If the Windows build toolchain cannot access the Linux checkout, use a separate checkout on a Windows volume. Record the platform and toolchain with results so Linux, cross-compiled, and Windows-native checks remain distinguishable.

## Automate the Windows desktop smoke test

From an interactive Windows PowerShell session, build the release executable and exercise it through Windows UI Automation.

```powershell
cargo build --locked --release
.\scripts\smoke-windows.ps1 -Executable .\target\release\tuskmanager.exe
```

The test starts its own instances with an isolated temporary settings directory. It waits for live data, sorts and searches by PID, pauses and resumes updates, opens both device chart sections, and checks Details and Services. It changes appearance through the exposed radio controls, then verifies the selected theme and other persisted settings on relaunch. It restores defaults and verifies a fresh launch. It exercises native keyboard editing when the test window owns focus and resizing when the window exposes a resize pattern. Run it from a standard shell for the standard-user case and an elevated shell for the administrator case. Use the same token for the test runner and the application.

If PowerShell treats the WSL checkout's share path as remote under `RemoteSigned`, use a Windows-local checkout or a Windows-local copy of the reviewed test script. [PowerShell execution policies](https://learn.microsoft.com/en-us/powershell/module/microsoft.powershell.core/about/about_execution_policies)

The launch test starts an isolated Windows PowerShell fixture from **Run new task**. It checks a missing executable, cancellation, exact argument passing, the child's administrator status, and the reported PID. The fixture writes its result inside the temporary test directory and exits.

## Measure the Windows performance baseline

Use the [Windows performance benchmark](docs/performance-baseline.md) from an interactive Windows PowerShell session. It records startup, idle CPU and memory, process visibility latency, and the environment. Keep the desktop undisturbed during a run and use the same test settings when comparing builds.

## Test changes

- Use deterministic fixtures for sorting, filtering, bounded metric history, and other view behavior. Keep fixtures synthetic.
- Run Windows integration tests for affected collection APIs, access-denied paths, and standard versus elevated launches. Test mutating actions against isolated disposable targets in a test environment as those features arrive.
- Automate GUI checks where practical with fixed input data and Windows accessibility or input APIs. Include keyboard interaction, layout and scaling, and any affected window behavior. Use a real Windows desktop for checks specific to its windowing or accessibility behavior.
- If an essential check still needs the project owner after attempting automation, stop at that gate and provide a reproducible procedure, environment requirements, and expected result. Record the pending result in the handoff.
- For performance changes, take before and after measurements on the same configuration. Report Windows build, hardware, sample interval, test duration, foreground state, and workload.

When reporting a regression, include the app version displayed in the navigation rail, the Windows build, the launch token, reproducible steps, and the expected and observed behavior. Redact personal process and account data. Follow the [security policy](SECURITY.md) for private vulnerability reports.

## Submit a cycle

Keep commits focused on one accepted cycle. Review the actual staged diff, including the lockfile. Provide a clear commit subject with a body that explains what changed, why it changed, how it was verified, and which roadmap items it addresses. Update [AI_HANDOFF.md](AI_HANDOFF.md) with the verification outcome and the next step.

## Versioning and releases

Every completed development cycle advances the package version in its commit. Use a patch increment by default and a minor or major increment for an explicitly scoped milestone. The first cycle starts at `0.1.0`. [Semantic Versioning](https://semver.org/)

`Cargo.toml` is the canonical version source. Cargo records the same package version in `Cargo.lock` and exposes it to the UI through `CARGO_PKG_VERSION`.

1. Set the next version in `Cargo.toml` and refresh `Cargo.lock` through Cargo. Run the locked build and checks using the new version.
2. Record user-facing changes under `Unreleased` in [CHANGELOG.md](CHANGELOG.md). Include the manifest, lockfile, and any changelog updates in the cycle commit.
3. Group related cycles into a coherent milestone when it makes sense. For the milestone commit, move the accumulated changelog entries into a dated section matching its package version. Check that the tag name is available, create the local `vX.Y.Z` tag for that commit, and verify that it resolves to `HEAD`. The inaugural standalone milestone is `v0.1.0`.

Keep milestone tags local until the owner authorizes publication. Push the milestone commit to `main` first, then run `git push origin refs/tags/vX.Y.Z` with the approved version.

A newly pushed `vX.Y.Z` tag starts the release workflow. The tagged commit must be in `main` and its Cargo package version must match the tag. The workflow runs the Windows and Linux checks and audit again, then publishes the Windows x64 ZIP and SHA-256 checksum with generated release notes. The workflow marks `0.x.y` releases as prereleases. Use a new version and tag to publish a correction. [Windows release runs](https://github.com/paolotreu-lsilastem/tuskmanager/actions/workflows/release.yml)
