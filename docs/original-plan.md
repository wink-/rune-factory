# Rune Factory original architecture proposal

Archived for the original design rationale and OpenPeripheral measurements. See the [current roadmap](../PLAN.md) for the implementation and scope.

> **Goal:** Build a repeatable **"Agent Next to the Loop" software factory** tailored for high-craft **Rust + Rune** Windows/cross-platform desktop software, extracting proven runtime primitives and CI/verification harnesses from `openperipheral-rs` (`v0.1.0`–`v0.5.1`) and combining them with modern 2025–2026 software-factory engineering patterns.

---

## 1. Research Foundations: Why "Agent Next to the Loop"?

Modern AI software engineering splits into three supervision topologies:

| Topology | Where the Human & Guardrails Sit | Throughput | Primary Failure Mode |
| :--- | :--- | :--- | :--- |
| **Human-in-the-Loop (HITL)** | **Inside** every turn (blocking tool/diff approvals) | Low (bottlenecked by human reading speed) | Approval fatigue; developers rubber-stamp large agent diffs |
| **Out-of-the-Loop ("Dark Factory")** | **Absent** from day-to-day runs; judged solely by final outcome | Very High | Silent architectural drift; reward-hacking in-repo tests unless isolated holdouts are airtight |
| **Human-on-the-Loop + Observer Sidecar ("Agent Next to the Loop")** | **Adjacent** to the builder loop via a non-blocking **Observer Sidecar** that compiles evidence & gates exceptions | High | Alert noise if sidecar thresholds or specs are vague |

`rune-factory` adopts the third model and grounds its architecture in six core practices from contemporary factory & harness engineering research:

1. **Agent = Model + Harness:** Foundation models are swappable commodities; durable velocity comes from the **harness** you own—repository rules (`AGENTS.md`), structured specs, typed tools/MCP, fast sensors, isolated git worktrees, and verification gates.
2. **Spec-Driven Development (SDD):** Human intent lives in a crisp spec (goals, constraints, invariants, visual scenes, acceptance scenarios) before code is written. Generated source is treated as replaceable while specs, scenarios, and harness contracts remain permanent assets.
3. **External Holdout Scenarios (Anti-Goodharting):** Never rely solely on unit tests authored by the same agent loop writing the implementation. Keep holdout scenarios and digital-twin assertions isolated from the builder's write scope so builders cannot weaken assertions to force a green run.
4. **Digital Twin Universe & Deterministic Simulators:** Real devices, external SaaS APIs, desktop OS windows, and hardware interrupts are slow, stateful, and unsafe for high-volume loops. Build fast, local behavioral twins (`replay` traces, `mock-bridge`, trait-abstracted OS/HID hosts) that inject disconnect faults, timing edges, and concurrency races deterministically in milliseconds.
5. **Evidence-Compiled Escalation:** Instead of dumping raw logs or raw 500-line diffs on the human, an independent **Observer Sidecar Agent** compiles an auditable **Evidence Bundle** (Clippy, unit/replay results, Rune layout-bounds pass/fail, `--snap` visual diff images, binary SHA-256 hashes, file-growth checks, inline PR review findings) and escalates *only* ambiguity, holdout failures, or explicit high-risk boundaries (`main` merges, releases, secrets).
6. **Three-Loop Continuous Improvement (Inner / Outer / Meta):**
   - **Inner Loop:** Spec -> isolated worktree implementation -> fast local gate (`check`).
   - **Outer Loop:** PR CI, holdout verification, independent code/diff review, parallel release packaging, and artifact verification.
   - **Meta Loop (`/learn`):** Whenever a human corrects an agent or uncovers a subtle failure (e.g., Windows sandbox IPC, cache key drift, missing edge reset), distill the root cause into `AGENTS.md`, skills, or lints so the entire factory permanently upgrades.

---

## 2. Empirical Lessons Harvested from `openperipheral-rs` (`v0.1.0` → `v0.5.1`)

Every abstraction in `rune-factory` is grounded in concrete measurements and friction points observed while building `openperipheral-rs`:

1. **Dual-Workspace Separation (`45s` vs. `16m+`):**
   - Splitting pure-Rust domain/protocol/runtime/CLI crates (`~20` crates in root workspace) from the Rune/wgpu/parley GUI crate (`crates/op-studio`, `471` crates excluded in its own workspace) kept inner-loop test cycles around `3–15s` and let CI path filters skip GUI builds on workspace-only PRs (`45s` CI!).
   - *Factory requirement:* Bake dual-workspace scaffolding, manifest-parity checks, and lockfile sync automation into the generator from Day 1.
2. **Headless Rune Tooling Turns Desktop UIs into Machine-Verifiable Artifacts:**
   - Windows agent sandboxes isolate interactive/tray apps onto `WinSta0\exebox-*`, hiding windows and stealing HID/mutex handles.
   - Keeping Rune's `tooling` feature compiled in gave us **three zero-window verification layers**: offline `Runtime<S>` simulated clicks/keystrokes, exact `rt.presented(key)` pixel-bounds assertions (e.g. checking modal containment and the lower-left `v0.5.1` badge on both 9-tab and 10-tab views), and GPU-rendered `--snap <out.png> --scene <name>` golden visual diffs.
   - *Quirk captured in harness:* Always invoke `--tree <temp-file> --scene <name>` and delete `<temp-file>` (since `--tree` treats the next argument as an output path), and use `--snap <out.png> --scene <name>`.
3. **Fight "God-File" Gravity Early in Rune Apps:**
   - Because Rune UI callbacks pass `&mut AppState`, fields and handlers tend to pile into a single struct/file. In `openperipheral-rs`, `state.rs` grew to `153 KB`, `live.rs` to `66 KB`, and `main.rs` to `59 KB`.
   - *Factory requirement:* Scaffold `state/<domain>.rs`, `views/<page>.rs`, and `tests/ui_bounds.rs` separately from turn 1, enforced by a sidecar file-size guardrail (`~30 KB` threshold).
4. **CI & Release Caching Is Architectural (`31m 26s` → `4m 47s`):**
   - Cold `v0.5.0` release builds took `31m 26s` because verification ran serially without `ci.yml`'s cache and tags uploaded a `1.31 GB` tag-scoped cache that future tags could never restore (GitHub Actions only inherits caches from `refs/heads/main`, never prior tags).
   - Adding `DEBUG=0`, `lld-link`, `STRIP=symbols`, matching `Swatinem/rust-cache@v2` job/shared keys, a `main`-only weekly release-cache warmer (`warm-release-cache.yml`), and parallel `workspace` + `studio` + `package` jobs gated by a SHA-256-verifying `ubuntu-latest` `publish` job cut `v0.5.1` end-to-end release time to **`4m 47s`** (`1m 09s` / `1m 56s` verify, `4m 06s` package, `27s` publish).
5. **Independent Review Layers Catch What Self-Tests Miss:**
   - Even after 8 green local checks and green CI, automated PR review on PR #8 caught a subtle P2 edge case (a G13 disconnect resetting button tracker state without re-centering `CrossDeviceEngine::last_stick`), which was fixed cleanly before merge.
6. **Hardware/OS Cockpit Bridge Doubles as the Factory Human Interface:**
   - An authenticated loopback HTTP/SSE + stdio MCP bridge (`op-cli mcp`) makes desktop apps inspectable by agents *and* lets long-running factory agents request physical/desktop human sign-off (`ask_hardware_approval`) without trapping the human inside a chat thread.

---

## 3. Target System Architecture ("Agent Next to the Loop")

```mermaid
flowchart LR
    H["Human Operator (Specs, Holdouts, Exceptions)"] --> Spec["Spec & Acceptance Contract"]
    Spec --> Inner["Inner Builder Loop (Isolated Git Worktree)"]

    subgraph InnerLoop["Inner Builder Loop"]
        Inner --> Edit["Modular Rust + Rune Edits"]
        Edit --> Gate["Fast Inner Gate (check.ps1: clippy, unit, Runtime tests)"]
        Gate -->|fail| Edit
    end

    Gate -->|pass| Sidecar

    subgraph Sidecar["Observer Sidecar Agent (Next to the Loop)"]
        Holdout["External Holdout Runner (read-only to builder)"]
        Twin["Digital Twin Replay & Fault Injection"]
        Visual["Rune Snapshot (--snap) & Bounds Auditor"]
        Review["Independent Diff & File-Size Reviewer"]
        Holdout --> Bundle["Signed Evidence Bundle"]
        Twin --> Bundle
        Visual --> Bundle
        Review --> Bundle
    end

    Bundle -->|repairable defect + trace| Inner
    Bundle -->|ambiguous spec or high-risk gate| Escalate["Desk Escalation (PR Summary / Cockpit MCP)"]
    Escalate --> H
    Bundle -->|all gates green| Outer["Outer Loop (Parallel CI & Release Workflows)"]
    Outer -->|human correction or new pitfall| Meta["Meta Loop (/learn -> AGENTS.md, Skills, CI)"]
    Meta --> Spec
```

---

## 4. Extracted Abstractions & Workspace Layout

`rune-factory` splits cleanly into **fast workspace crates** (root `Cargo.toml`) and a **template / UI layer** (`crates/rune-kit` + `templates/`):

```text
rune-factory/
├── Cargo.toml                         # Root fast workspace (cli, sidecar, bridge, host-core)
├── AGENTS.md                          # Day-1 factory & builder/holdout rules
├── PLAN.md                            # This blueprint
├── crates/
│   ├── rune-kit/                      # UI design system, AppShell, lower-left version badge, bounds test DSL
│   ├── desktop-host/                  # Single-instance IPC, --version/--tray/--exit, tray mood ring, atomic XML/ZIP store
│   ├── factory-bridge/                # Loopback HTTP + SSE + token auth + stdio MCP server + approval protocol
│   ├── factory-sidecar/               # Observer sidecar: holdout runner, digital-twin harness, visual diff, file-size audit, evidence JSON
│   └── factory-cli/                   # `rf new`, `rf check`, `rf sidecar watch`, `rf diff`, `rf mcp`, `rf package`
├── holdouts/                          # Schema & runner conventions for external holdout scenario packs
├── templates/
│   └── rust-rune-app/                 # Starter dual-workspace repo (core + cli + studio + workflows + scripts)
├── scripts/
│   ├── check.ps1                      # Unified dual-workspace verification gate
│   ├── ui-diff.ps1                    # Golden baseline vs. --snap visual regression diff
│   └── package.ps1                    # Lock-safe, THIRD-PARTY-NOTICES, SHA-256 & extracted smoke-check packager
└── .github/workflows/
    ├── ci-reusable.yml                # Reusable workflow_call: path filter, MSVC cache, dual clippy/test
    ├── release-reusable.yml           # Reusable workflow_call: meta -> parallel verify+package -> SHA-256 publish
    └── warm-release-cache.yml         # Main-branch + weekly release cache keepalive
```

### Key Crate Responsibilities

1. **`crates/rune-kit` (UI Design System, Shell & Bounds Test DSL)**
   - Extracts semantic palette tokens, typography scale (`font_h1`..`font_mono`), `card`, `badge`, `pill_btn`, `action_btn`, `setting_toggle`, `modal_overlay`, and `AppShell` (sidebar with pinned lower-left `vX.Y.Z` + target platform badge, header status/toasts, scrollable body, footer bar).
   - Provides a `bounds` test helper over `rune::Runtime<S>`: `tap`, `assert_inside`, `assert_no_overlap`, `assert_pinned_bottom`, `assert_no_overflow(window_w, window_h)`.
   - Keeps golden `--snap` scene registration ergonomic and enforces headless `tooling` compatibility cleanly.

2. **`crates/desktop-host` (OS Lifecycle, Tray & Persistence)**
   - Standardized CLI flag parser (`--version` / `-V`, `--tray`, `--exit`, `APP_INSTANCE` isolation for tests) and single-instance listener/forwarder.
   - Programmatic RGBA ring/mood `Tray` controller (`Idle` / `Paused` / `Busy` + versioned tooltip).
   - XXE-safe XML / forward-compatible config loader, atomic temp-file replacement, SHA-256 tamper-checked `.opbundle`-style backup archives, and safe autostart wrappers.
   - Generic `AppHost` trait (`LiveHost` vs. `OfflineDemoHost`) + `rune::Waker` background worker coordinator so `--snap` scenes never touch live devices or OS hooks.

3. **`crates/factory-bridge` (Loopback Telemetry, SSE & MCP)**
   - Generic loopback `127.0.0.1` HTTP server with rotatable bearer auth token, `/health`, `/events` SSE stream, `/cards` notification/approval queue, and `/mcp` handler.
   - Companion stdio JSON-RPC 2.0 MCP server (`rf mcp`) that discovers running local app config automatically so AI agents (including the Observer Sidecar or external assistants) can inspect health, push status cards, or request `ask_hardware_approval` / desktop confirmations.

4. **`crates/factory-sidecar` (The "Agent Next to the Loop" Engine)**
   - **Independent Evidence Collector:** Executes verification steps *outside* the builder's prompt context:
     - Runs deterministic trace/fault replay (`disconnect`, out-of-range inputs, boundary timings) against target simulators.
     - Runs external **Holdout Scenarios** stored outside the builder worktree and computes pass ratios + detailed trace diffs without leaking holdout source unless debugging via operator escalation.
     - Compares `rt.presented()` bounds & `--snap` PNG pixel diffs against baseline scenes (`ui-diff`).
     - Enforces structural hygiene (`#![forbid(unsafe_code)]`, max file byte threshold, manifest/lockfile version parity, inline review readiness).
   - **Escalation Router:** Emits a concise structured **Evidence Bundle** (`evidence.json` + Markdown summary + diff PNGs) and routes clean passes to PR/merge readiness or escalates unresolved ambiguities / risky operations to the operator.

5. **`crates/factory-cli` (`rf`)**
   - `rf new <app-name>`: generates a complete dual-workspace Rust + Rune desktop repo from `templates/rust-rune-app/` with `AGENTS.md`, reusable workflows, packaging scripts, and starter scenes.
   - `rf verify`: runs the tiered inner + sidecar verification pipeline and outputs an Evidence Bundle.
   - `rf watch --worktree <path>`: runs in sidecar mode alongside an active coding agent worktree, reporting drift/regressions immediately when commits or file saves settle.
   - `rf holdout <dir>`: executes external holdout scenario packs against a candidate binary/CLI.

---

## 5. Phased Implementation Roadmap

### Phase 0 — Bootstrap & Reusable Ops/CI Core *(Current Milestone)*
- [x] Initialize `rune-factory` repository, `AGENTS.md`, `README.md`, and `PLAN.md`.
- [ ] Extract genericized `scripts/check.ps1`, `scripts/ui-diff.ps1`, `scripts/package.ps1`, and reusable `.github/workflows/*-reusable.yml` from `openperipheral-rs`.
- [ ] Verify YAML & PowerShell AST syntax cleanly via CI on `rune-factory` itself.

### Phase 1 — `desktop-host` + `rune-kit` Extraction
- [ ] Stand up root workspace (`Cargo.toml`) and excluded UI workspace (`crates/rune-kit` or example Studio binary) matching the dual-workspace pattern.
- [ ] Implement `rune-kit` theme, `AppShell` (with lower-left `vX.Y.Z` badge), and `Runtime<S>` layout-bounds assertion helpers.
- [ ] Implement `desktop-host` (`--version`, `--tray`, `--exit`, single-instance lock, tray ring icons, atomic persistence, SHA-256 ZIP backup, `Host` + `Waker` pattern).
- [ ] **Done Gate:** Example hello-world Studio compiles headless, passes layout-bounds unit tests, renders `--snap` PNG cleanly, and passes `check.ps1`.

### Phase 2 — `factory-bridge` + App Template (`rf new`)
- [ ] Extract generic loopback HTTP/SSE/token server + stdio MCP client/server (`ask_approval`, `push_status`, `health`).
- [ ] Build `templates/rust-rune-app/` integrating `rune-kit`, `desktop-host`, `factory-bridge`, companion CLI (`replay`, `mock-bridge`, `mcp`), and reusable GitHub Actions workflows.
- [ ] Implement `rf new` scaffolding CLI and test generating + building + packaging a fresh throwaway app in CI end-to-end.

### Phase 3 — `factory-sidecar` ("Agent Next to the Loop")
- [ ] Define JSON schema for **Spec Contracts**, **External Holdout Scenarios**, and **Evidence Bundles**.
- [ ] Implement sidecar checks: external holdout runner, visual `--snap` diff wrapper, module byte-size guardrail, and clean PR Evidence Summary generator.
- [ ] Add `rf watch` background worktree observer + optional Cockpit MCP status card publisher (shows live inner/sidecar pass state on desk hardware or tray).

### Phase 4 — Validation Run: Build App #2 Through the Factory
- [ ] Pick a small real desktop utility (e.g., an HID telemetry/audio/macro companion or local MCP Cockpit viewer) written from a **Spec + External Holdouts** using `rf new`.
- [ ] Measure wall-clock time from `rf new` -> green PR -> verified GitHub Release ZIP and inspect the Evidence Bundle + Meta-Loop `/learn` captures.

---

## 6. Open Design Decisions to Confirm Before Phase 1 Coding

1. **Git dependency vs. local/private crate path for `rune`:** Pin exact `rune` git `rev` in a single shared manifest or allow workspace patch override? (Recommend: pin exact `rev` in template `[dependencies]`/`[patch.crates-io]` + automate lock-update bumps.)
2. **Where holdout scenarios live:** A companion private `-holdouts` directory/repo outside agent write access, vs. a dedicated `--read-only` mounted path passed to `rf holdout`?
3. **Minimum sidecar stack:** Keep Phase 3 pure deterministic Rust first (`holdout + visual diff + policy + evidence JSON`), and make optional LLM-as-judge trajectory scoring a pluggable evaluator later so there is zero API key requirement to run local CI.
