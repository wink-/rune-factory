# `rune-factory`

An **"Agent Next to the Loop" Software Factory** for building, verifying, and shipping high-craft **Rust + [Rune](https://github.com/anomalyco/rune)** desktop applications.

Born directly out of building [openperipheral-rs](https://github.com/wink-/openperipheral-rs) (`v0.1.0` → `v0.5.1`) with autonomous coding agents, `rune-factory` turns the lessons from a fast Windows desktop project—dual-workspace speed, headless GPU UI verification, deterministic hardware simulators, `4m 47s` parallel cloud releases, and sidecar/Cockpit human supervision—into reusable Rust crates, templates, and verification harnesses.

## Core Idea

Instead of putting a human **inside** the execution loop (slow PR/tool micromanagement) or completely **outside** the loop (silent drift and reward-hacked unit tests), `rune-factory` pairs autonomous builder loops with an **Observer Sidecar Agent ("Next to the Loop")**:

- **Builders build in isolated worktrees** against modular crates (`rune-kit`, `desktop-host`, `factory-bridge`) and fast inner-loop checks.
- **The Sidecar observes trajectories, holdout scenarios, digital-twin replays, Rune pixel/bounds diffs, and diff policies** out-of-band—compiling machine-verifiable evidence bundles.
- **The Human stays "on/next to the loop"**, approving intent specs, resolving true exceptions or structural escalations (even directly via a desk Cockpit / MCP bridge), and reviewing compiled proof rather than raw diffs.

## Documents

- [PLAN.md](./PLAN.md) — Research synthesis, empirical lessons from `openperipheral-rs`, extracted crate abstractions, sidecar architecture, and phased implementation roadmap.
- [AGENTS.md](./AGENTS.md) — Workspace engineering guardrails for humans and autonomous agents.
