# Working on TuskManager

TuskManager is an AI-developed Rust desktop app for Windows 11. The first release target is functional parity with Windows Task Manager. Improvements in speed, stability, usability, and security must be measured against that baseline. The project owner sets priorities and decides changes in scope. Use Italian in conversations with the owner and English in code, comments, documentation, tests, and commit messages.

## Resume work

1. Read [AI_HANDOFF.md](AI_HANDOFF.md) for the latest verified state, then read the relevant items in [ROADMAP.md](ROADMAP.md) and [CHANGELOG.md](CHANGELOG.md). Check the worktree and recent commits before editing. Treat the current code and test results as the source of truth when handoff notes become stale.
2. Select the roadmap item or related items authorized by the owner. Use the existing acceptance criteria and agree with the owner when a material product decision remains unclear. Record new requirements or issues using stable roadmap IDs when they affect planned work.
3. If coordinating sub-agents, assign disjoint files or verification tasks. Integrate and verify their results once at the cycle level. The coordinating agent owns the final diff and commit.

## Complete a cycle

1. Implement the smallest complete change for the selected acceptance criteria. Preserve unrelated work in the tree. Keep Windows access and permissions explicit, and add regression coverage when behavior changes.
2. Advance the package version and refresh the lockfile using the [versioning procedure](CONTRIBUTING.md#versioning-and-releases). Run the locked checks in [CONTRIBUTING.md](CONTRIBUTING.md) using the version being committed. Use deterministic tests for application behavior and Windows-native tests for Windows integration. Try automated desktop checks before asking the owner for a manual test. If a necessary test still requires a person, stop at that gate and ask the owner with the exact steps and expected result.
3. Update the roadmap status, the user-facing documentation and changelog where relevant, and the handoff. Record exact commands, environments, outcomes, and any remaining gaps. Status requires the stated acceptance criteria to be met.
4. Review the diff, stage cycle files only, and make one focused commit with the manifest and lockfile. Use a short English subject and a body describing the scope, reason, verification, and any limitations. Reference the roadmap items. For a milestone, include its dated changelog section in the commit and check that the corresponding `vX.Y.Z` tag resolves to `HEAD`. Check the worktree status.

In a single-cycle request, stop after that commit and any milestone tag. In a multi-cycle request, repeat the full sequence independently for each cycle and continue until the requested scope is complete or an owner decision or required manual test blocks progress.

Keep the handoff usable without conversation history. Include the latest completed roadmap items, the next concrete item or decision, relevant environment constraints, and pending verification. Link to evidence where it exists. Keep long-lived decisions in the architecture or roadmap and omit personal paths, secrets, and real process data from public files.
