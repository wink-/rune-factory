# Rune Factory

> **Status: parked / retired (2026-12-30).** Rune Factory is no longer under active maintenance. New UI work in the lab uses Blood's first-party `pkg/ui`, which ports Rune's UI model into Blood; Rust+Rune remains upstream for Rune itself (including OpenCode Desktop). The Rune pin is frozen, the weekly drift reminder is disabled, and the repository is kept as a reference for Rust+Rune apps, components and tests.

Build Rust desktop and browser apps with [Anomaly's Rune](https://github.com/anomalyco/rune), then check their behavior and appearance headlessly.

[Browse the gallery](https://wink-.github.io/rune-factory/) · [Try the live grid](https://wink-.github.io/rune-factory/dispatch/?renderer=cpu) · [Windows quickstart](docs/quickstart.md) · [Download](https://github.com/wink-/rune-factory/releases/latest)

## Work on an existing Rune app

From the application root run `rf discover`, then `rf doctor --project`. These read frozen Cargo metadata, lockfiles and source. Preview an optional local profile with `rf adopt --dry-run`. The app keeps its own Rune revision, layout, scripts and dependencies.

Use `rf api El::focusable` to look up a method and `rf sample accessibility` for a keyboard test without Kit. With an existing Rune tree capture, run `rf audit all --tree capture.json` or `rf inspect --tree capture.json --key save --json`. Neither starts the app. See the [existing app guide](docs/existing-apps.md) and [read-only OpenPeripheral benchmark](benchmarks/openperipheral/README.md).

For existing projects, [isolate test data and preview a capture matrix](docs/existing-apps.md#isolate-test-data). Use `rf audit all --tree captures --group --json` to group findings by control and `rf sample focus-recovery` for a keyboard traversal and scroll test.

## Create your first app

With the [prerequisites and CLI installed](#install), run `rf doctor` to check the pinned tools, then `rf demo desk-watch`. The demo creates a fresh project, runs tests, captures the overview and prints its verified controls. The first build downloads dependencies. Open `desk-watch/build/evidence.json` for the image path or use `rf demo desk-watch --no-render` in CI.

## Explore

[Room Book trial](benchmarks/rooms/README.md) shows the code, three renders and eight independent tests from a timed build of a community center booking app.

- [Rune Builder](.agents/skills/rune-builder/SKILL.md) is the Codex skill for new and existing Rune apps.
- [Pulse](templates/desktop-app) is a runnable template. Its core, replay CLI and Studio share deterministic service data.
- [Field Notes](docs/components.md) is a searchable collection of compiled Rust examples with screenshots and interaction tests.
- [Rune Extras](components/README.md) provides fifteen components, a showcase and an independent Print Desk application that checks their public APIs.
- [Keyboard shortcuts](components/SHORTCUTS.md) connect the reusable Rune Extras components to a searchable command palette and rebindable keys. See the [keyboard benchmark](benchmarks/keyboard/README.md) for repeatable checks.
- [Standalone Rune Grid](components/grid-element/README.md) embeds the editable grid in an existing page with `<rune-grid>`. See the [AG Grid Community comparison](benchmarks/standalone/README.md) for limitations, measurements and a runnable demo.
- [Dispatch](components/web-grid/README.md) runs the editable Rune Extras grid in a browser. See [browser measurements](benchmarks/browser/README.md) for the WASM download, interaction latency and scaling limits.
- [Dispatch with Laravel Rust](templates/dispatch/README.md) runs the same grid against a million PostgreSQL shipments. See the [release benchmark](benchmarks/dispatch/README.md) and [component compatibility](components/COMPATIBILITY.md).
- [Workbench for the web](templates/dispatch/APPS.md) shares a continuously scrolling [Rune grid](components/rune-grid) across portfolio, inventory, CRM, ledger, operations and Dispatch. See the [local measurements](benchmarks/workbench/README.md).
- [Rune Charts and Dashboard](components/rune-charts/README.md) add 19 chart types, including sparklines, to the six browser apps. See [linked selection and filters](templates/dispatch/APPS.md#use-the-charts) and [chart measurements](benchmarks/charts/README.md).
- [Rune Workbench](components/apps/README.md) exercises a [shared design system](components/DESIGN.md) in five applications. The [skill benchmark](benchmarks/queue/results.md) compares three fresh builders on one brief.
- [`rf`](crates/factory-cli) looks up the app's Rune APIs, creates apps, checks scenes, compares upstream revisions and packages Windows releases.

![Pulse showing three healthy services, one degraded queue and one offline search index](docs/images/overview.png)

## Install

Use Git, Rustup, PowerShell 7.3+ and, on Windows, Visual Studio C++ build tools with the MSVC Rust toolchain. The project pins Rust 1.99.1 and [Rune `d8452f8`](https://github.com/anomalyco/rune/commit/d8452f85de5887ea20a6bed4a20c79f641682170). After a pin change, use the [matching Rune CLI](docs/quickstart.md) and rebuild `rf`. First builds need network access to fetch the pinned sources.

From this checkout, run the installer once.

```powershell
pwsh -NoProfile -File scripts/install.ps1
```

It installs `rf` through Cargo, installs the pinned Rune CLI if absent and copies the skill to the user's Codex skills directory. Use `-SkillOnly` to copy just the skill. For an existing installation, `pwsh -NoProfile -File scripts/install.ps1 -Update` saves the previous skill under `$CODEX_HOME/skill-backups` (default `~/.codex/skill-backups`) and replaces it. Start a new Codex thread after installing.

> Use $rune-builder to build a native desktop utility for comparing two folders. Include an empty state and a readable differences view. Test keyboard navigation and inspect screenshots at narrow and wide sizes.

For a manually managed installation, the canonical skill is [`.agents/skills/rune-builder`](.agents/skills/rune-builder). The CLI embeds the template at compile time. After changing template files, run `cargo install --locked --path crates/factory-cli` again with Rustup first on PATH.

To verify an installation from this checkout, run `pwsh -NoProfile -File scripts/check-installed.ps1`. It compares the installed skill and component modules to the checkout, generates a fresh app under `build/installed` and exercises both the documented grid and desktop frame with headless runtime tests.

## Try the workflow

Run these commands from a directory where you want to create a new project. The generator requires a new directory name and refuses to overwrite an existing one.

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
rf new desk-watch
Set-Location desk-watch
rf check
rf verify
rf gallery
```

Open `build/gallery.html` in a browser. It embeds the local Rust files, twelve Rune renders and the verified bounds of the controls. Search for `datatable`, `TextInput` or `Dialog`. Select a scene to check its appearance and accessibility details, then copy the Rust. The guide runs offline. From the Factory repository root the output is in `templates/desktop-app/build/`.

## Find a working pattern

```powershell
rf samples empty textinput
rf sample library
rf sample navigation
rf api TextInput --json
```

The first three commands read the CLI's embedded examples, even outside an app. The last resolves the app's locked revision and searches the corresponding Git objects in Cargo's cache. Results include source file, line, excerpt and a pinned link. Specify `--manifest-path <ui-Cargo.toml>` for another workspace or `--rev <full-sha>` for a cached commit. Fetch missing dependencies with `cargo fetch --locked` in Studio. A project using local paths or forks needs direct source inspection. Outside a Cargo project the CLI uses the bundled revision.

## Verify a change

| Command | Result |
| --- | --- |
| `rf doctor --json` | Checks Git, PowerShell, Rustup, the pinned Rust tools and the Rune CLI revision. A failing check exits nonzero with a suggested fix. It does not compile a test project. |
| `rf demo [name] [--no-render]` | Generates and verifies an editable app in a new directory. Defaults to `rune-demo`. |
| `rf new <name>` | An editable copy of the dashboard with renamed crates, its own scripts, pinned Rune dependencies and two Cargo lockfiles |
| `rf check` | Formatting, strict Clippy, tests and a replay for the fast workspace |
| `rf verify` | Adds Studio version and pin checks, runtime tests, names, roles, actions, bounds, separation rules and headless PNGs |
| `rf verify --scene issues` | Runs tests and captures a single scene for diagnosis |
| `rf verify --no-render` | Checks both workspaces without capturing scenes |
| `rf inspect --scene overview --key theme --json` | Reads the declared switch, supported actions and checked state from the last successful scene capture |
| `rf gallery` | Tests and renders local examples, then writes `build/gallery.html` and `build/gallery.json` |
| `rf extras` | Lists the desktop design system and reusable components, their Rust entry points and capabilities |
| `rf extras shortcuts --json` | Shows command registration, default bindings, recorder, conflict checks and profile storage |
| `rf extras design --json` | Shows the shared Kit theme, typography, density, window frame and consumers |
| `rf extras grid --json` | Returns the embedded UI module, API, limitations, Rune revision and example names |
| `rf diff <baseline-dir> <current-dir> --json` | Reports per-image pixel differences and both filename lists. Add `--intersection` to tolerate unpaired files while still checking every shared pair. |
| `rf audit compare before after --json` | Compares saved Rune tree directories for new and resolved findings, unmatched scenes and changes in capture conditions. |
| `rf api Cx --methods` | Reads signatures at the application's locked revision. Use `rf api --diff SHA..SHA` to compare cached revisions. |
| `rf package` | Runs verification and creates a Windows ZIP with dependency notices, hashes and extracted binary smoke checks |

Run builds, tests and scripts only in projects you trust. The default check, verify, gallery and package workflows above use Factory project scripts. For an existing app, use [native Cargo or an explicit check script](docs/existing-apps.md). The [template README](templates/desktop-app/README.md) lists standalone equivalents and how to declare expected controls. Older projects retain their own scripts when you update `rf`. Run `rf <command> --help` for individual options.

Read `build/evidence.json` for the last run's mode and status. A full run writes fresh PNGs under `build/runs/<id>`. Open them and compare them with the requested behavior. Check the light and dark themes, text clipping and focus states. Generate and review a separate candidate when changing a baseline.

## Inspect behavior

Run `rf verify`, then `rf inspect` to browse all captured controls. Filter by scene or key and append `--json` for an agent. The command reads local evidence without starting an app. It omits raw text and undeclared nodes. A fast or no-render run replaces the evidence, so capture a scene again before inspecting. See [the starter's keyboard checks](templates/desktop-app/crates/pulse-studio/tests/support/mod.rs).

For an active Workbench grid, [enable read-only inspection](templates/dispatch/APPS.md#inspect-the-grid). The [action registry](components/SHORTCUTS.md#inspect-commands) reports available commands, bindings and disabled reasons. The optional grid history distinguishes requested actions from changes the host applied.

## Check Rune upstream

The current pins are `d8452f85de5887ea20a6bed4a20c79f641682170` in both
[`templates/desktop-app/crates/pulse-studio/.rune-pin.json`](templates/desktop-app/crates/pulse-studio/.rune-pin.json)
and [`components/.rune-pin.json`](components/.rune-pin.json). `scripts/check-rune-pins.py` checks that both pins
and every Rune `rev` in the Cargo manifests and lockfiles agree. The Cargo files are read as TOML: a dependency
is found wherever Cargo lets one be declared, on one line, as a table or as the replacement of a `[patch]`
table, and a `branch`, a `tag` or a commit SHA in a comment is not a pin; each lockfile is read by its
`[[package]]` sources, by the `rev` each asks for and by the commit each resolved to. The script needs Python
3.11 or later:

```sh
python scripts/check-rune-pins.py --offline
python scripts/check-rune-pins.py --upstream-ref dev
```

Upstream drift is a warning by default because a bump requires the Windows re-evaluation gate; add `--strict` to
fail on drift beyond `--max-ahead`. The offline tests are `python -B scripts/test_rune_pins.py`. CI runs both the
offline tests and the upstream check. At the 2026-12-19 audit the pins were consistent and upstream `dev` was
about 2,100 commits ahead (it advanced from 2104 to 2106 during the audit). The pins then moved to `d8452f8`,
checked with the offline gate and the browser checks on GitHub-hosted runners and with the Windows
re-evaluation gate on a Windows machine with an AMD Radeon RX 6600 XT. See
[docs/verification.md](docs/verification.md) for what that covered and what it did not, and
[docs/rune-pins.md](docs/rune-pins.md) for the policy and the exact re-evaluation commands.

A weekly reminder keeps that distance visible. The `Rune pin drift` workflow runs the check against `dev` every Monday
at 07:00 UTC with `--max-ahead 250`, and `scripts/pin-drift-issue.py` keeps one issue up to date with the distance,
the pin's age and the compare link: opened or edited while `dev` is further ahead than that, closed when it is not.
It reminds and bumps nothing; a bump still needs the gate. `python -B scripts/test_pin_drift_issue.py` tests it offline.

1. Run `rf upstream` to read the local pin, the current GitHub `dev` commit and a comparison URL. This needs a network connection. Append `--json` for scripts. `samples`, `sample` and `api` also accept that flag.
2. Review the proposed commit. Run `rf trial <full-sha>` in a trusted directory. This builds dependencies and executes tests, so choose code you trust. Allow space and time for two clean Rust builds.
3. Read `build/upstream/<run>/trial.json`. Inspect `baseline/pulse/build` and `candidate/pulse/build` inside the run. Only the new candidate is repinned. Both copies come from the installed CLI. The comparison checks exact pixels, viewports and declared accessibility data. Any difference requires review and returns a failing exit status.
4. If the new pin needs changes in the starter, add `--starter-patch starter.patch` to step 2, with `rf` built from the base commit and `starter.patch` a `git diff --binary <base>..<head> -- templates/desktop-app` of the refresh branch. The candidate is patched and then repinned. To compare two app folders that were built earlier, such as the two sides of earlier runs, run `rf trial --compare BEFORE AFTER`; it builds nothing and writes its own `trial.json`. Across two pins the comparison is a report to read rather than a gate to pass: a pin that redraws text changes pixels, and every changed pair is named.
5. Test your own app separately before changing its pinned source. The trial never promotes a commit. For repeated runs, Cargo caches live under `build/upstream`. To reuse an existing baseline build, set `RF_BASELINE_TARGET_DIR` to its absolute Cargo target directory and avoid concurrent builds there.

## Work on Rune Factory

The root Cargo workspace builds the CLI and the `rune-extras-core` models and the `workbench-core` domain logic. The [components workspace](components/Cargo.toml) contains the UI library, showcase and five desktop binaries. The template has a separate fast workspace and an excluded Studio workspace. Run the repository checks with Python 3 and PyYAML in addition to the tools above.

```powershell
python -m pip install --target build/skill-deps PyYAML
pwsh -NoProfile -File scripts/check.ps1
```

The script checks the skill, workflow YAML, PowerShell syntax, CLI, template and generated apps. It includes `scripts/check-components.ps1`, which writes the [Rune Extras guide](components/README.md#verify-the-library) to `build/components.html` and the [five-app guide](components/apps/README.md) to `build/apps.html`. Use `-CompareImages` to compare the template against [the reference PNGs](docs/images) on a matching renderer. Use `-NoRender` for the Windows CI path without GPU capture. Rendering and release packaging were tested locally on Windows.

See the [Windows verification record](docs/verification.md), [roadmap](PLAN.md), [engineering rules](AGENTS.md) and [changelog](CHANGELOG.md).

## License

Rune Factory and its starter code use the [MIT license](LICENSE). Keep the notice with copies of the template. Dependencies and bundled fonts retain their own licenses.
