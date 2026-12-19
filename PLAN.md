# Rune Factory roadmap

The goal is for an agent to turn a request into a maintainable Rune app, exercise its controls, inspect real renders and explain the result. The [original proposal](docs/original-plan.md) preserves the OpenPeripheral benchmarks and longer-term supervision design.

## Implemented in 0.3.0

The CLI checks local tools with `rf doctor`, creates a verified first app with `rf demo` and reports declared controls with `rf inspect`. The public gallery pairs the offline examples with a live Dispatch grid.

[Rune Workbench](components/apps/README.md) applies the [design system](components/DESIGN.md) to a SQLite explorer, a paper portfolio, a file browser, a task board and a text workflow. The [repair queue benchmark](benchmarks/queue/results.md) reports independent checks on three skill revisions. [Application patterns](.agents/skills/rune-builder/references/application-patterns.md) capture the reusable decisions.

The [Rune Extras library](components/README.md) adds a fast model crate, an independent UI workspace and a showcase. Each entry has a second use in the [Print Desk trial](components/evaluation/README.md). The verification script creates a new consumer, runs its tests and compares the embedded component sources to the checkout. The [skill](.agents/skills/rune-builder/references/component-development.md) records the lessons and the criteria for reuse.

## Implemented in 0.2.0

1. The CLI resolves the UI workspace's actual Rune commit, finds definitions and examples in its local checkout and links to upstream source. The skill guides the user from a concrete behavior to a tested pattern.
2. The [component catalog](docs/components.md) includes search, a virtual table, weekly charts, a picker, a confirmation dialog and a minimal app. The offline gallery combines local source, renders and accessibility details.
3. Scene checks now name the affected control, describe invalid geometry or missing accessibility behavior and support a single-scene rerun. The repository checks exercise failing fixtures and fresh generated apps.
4. A separate scratch trial compares a trusted upstream commit with the embedded baseline. Both get the same tests, scene contracts and pixel comparisons. The [verification record](docs/verification.md) describes what the results cover.

## Implemented in 0.1.0

1. **Skill.** The repository owns a portable [Rune Builder skill](.agents/skills/rune-builder/SKILL.md). It supports existing applications and new projects. The [pinned Studio configuration](templates/desktop-app/crates/pulse-studio/.rune-pin.json) gives new projects a tested starting point.
2. **Reference UI.** Pulse demonstrates an offline model, named scenes, responsive rows, theme and filter controls, and a replayed recovery. A minimal example shows keyboard activation. [Component references](docs/components.md) point to the tested source.
3. **Validation.** The full check verifies both app workspaces, captures all declared scenes and checks the accessibility tree. The local development trial used the skill to adapt a fresh scaffold into a two-team scoreboard, including increment, reset, tie and lead changes. Scratch projects stay under ignored build directories.
4. **Reusable tools.** The CLI embeds the template, delegates app-specific steps to versioned PowerShell scripts, and compares decoded PNGs. Windows CI exercises the offline path. The local Windows package gate extracts and checks the built binaries.

## Rune pin policy

The standing rule (approved 2026-12-19) is that **any Rune SHA/pin bump triggers a rune-factory re-evaluation**. Factory tracks a full `dev` SHA, not a release tag: the template Studio pin is canonical for generated projects, the components pin mirrors it, and the Cargo manifests, lockfiles and CLI-embedded pins must change together. `scripts/check-rune-pins.py` checks consistency and reports upstream drift; a bump still requires the Windows re-evaluation gate. Details and current audit: [docs/rune-pins.md](docs/rune-pins.md).

## Next work

The [Room Book trial](benchmarks/rooms/README.md) exercised one new brief with eight withheld cases. Use a fresh task for the next trial.

- Grow the reference catalog from real product needs. Require a compiled example, a behavioral test and an inspected scene before listing a component.
- Repeat the skill benchmark on unseen tasks in randomized order with isolated build targets. Review behavior and accessibility with people who use those workflows.
- Add independent verification when there are operator-owned acceptance packs. Keep those outside the builder's write scope. Start with deterministic checks and separately controlled evidence. The current report is local, unsigned and produced by the app's scripts.
- Consider an observer, watch mode, MCP notifications and release publishing only after the independent checks demonstrate a need for them. No background service, hardware access or API key is needed for the present workflow.
