# Windows verification for Rune Factory

## 0.3.4 release checks

The [workflow](../.github/workflows/ci.yml) runs Windows desktop and browser jobs in parallel. The desktop job exercises the offline gate, installs the CLI and skill, checks their versions and compiles the grid, keyboard and design examples in a fresh project. The browser job builds both WebAssembly variants and runs Chromium on synthetic datasets through 100,000 rows. Workbench uses local stub responses to check command availability, focus, inspection opt-in, failure recovery and redaction.

On Windows x64 with the pinned Rust and Rune tools, Python with PyYAML and Node installed, run these from the repository root in a fresh PowerShell session. The Rust flags replace local user and workspace paths in compiler diagnostics embedded in distributed binaries. Run one packaging script at a time because both render the gallery.

```powershell
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=/developer$([char]31)--remap-path-prefix=$PWD=/factory"
pwsh -NoProfile -File scripts/package-factory.ps1
pwsh -NoProfile -File scripts/package-gallery.ps1 -Setup
```

The first script runs the full repository gate and checks the extracted release CLI by creating, verifying and inspecting a fresh starter. The second runs the browser tests, renders the examples and checks mobile layout, scene selection and live filtering against the extracted gallery. Both write archives and SHA-256 sidecars in `build/packages/rune-factory-0.3.4/`. Each archive has its own file checksums, license and dependency notices.

After publishing both ZIPs and their sidecars on the release, run the [Pages workflow](../.github/workflows/pages.yml) from the permitted `main` branch. Pass the published version as an input. The workflow checks both sets of gallery hashes before deploying. Wait for the workflow to complete, then test the public site.

```powershell
gh workflow run pages.yml --ref main -f tag=v0.3.4
# After the Publish gallery job succeeds
node scripts/browser/gallery.mjs https://wink-.github.io/rune-factory/
```

## Historical 0.2.0 checks

Local checks on December 12, 2026 used Rust 1.99.1 for `x86_64-pc-windows-msvc` and PowerShell 7.7.0. The application version is independent of the Factory version. The Pulse starter remains at 0.1.0.

## Rune Extras

The repository gate includes [component verification](../scripts/check-components.ps1). It also runs the [keyboard check](../scripts/check-keyboard.ps1), which fails when a keyboard test runs without being counted. See the [trial results](../components/evaluation/README.md) for the test matrix, timings and scope. The component report and images are separate from the Pulse baselines and the Field Notes gallery.

The unreleased checkout passed 26 Factory CLI tests, 19 component model tests, 54 showcase tests and 19 Print Desk tests. Its component guide links 54 verified PNGs. The installed CLI matched all fifteen component modules and the portable data table. The installed skill matched all thirteen files in the repository copy. A fresh `parts-log` project passed offline verification and compiled the [documented grid example](../components/README.md#connect-a-grid) with a Runtime test for rejection, correction and automatic reordering.

Repeat the installed-tool checks with [scripts/check-installed.ps1](../scripts/check-installed.ps1) after running the installer. The normal repository gate uses its workspace build of the CLI to keep CI independent of the user's installation.

## Repeat the checks

From a trusted Factory checkout with the [prerequisites](../README.md#install) installed, run these commands.

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
python -m pip install --target build/skill-deps PyYAML
pwsh -NoProfile -File scripts/check.ps1 -NoRender
pwsh -NoProfile -File scripts/check.ps1 -CompareImages
```

Use `-CompareImages` on a matching renderer. The first pass exercises the Windows CI path. The second adds graphics, accessibility contracts, exact dashboard image comparison and validation of the embedded guide. Each creates a fresh `demo-app` under `build/scaffold`. Generated projects can reuse already compiled Rune dependencies. Each scene is captured by one offscreen run that writes its accessibility tree and PNG. Up to four runs overlap on a machine with eight or more logical processors, and fewer elsewhere; set `RF_SCENE_JOBS` to choose. The full gate compares the dashboard against approved images and checks the guide against that run's actual Rust sources and PNGs.

The table below records the original 0.2.0 release. The additional component work above also expands Field Notes to eight sources, twelve scenes and ten runtime tests.

| Check | Local result |
| --- | --- |
| Skill | Skill-creator validation passed on the repository and installed copies. Skill references and workflow YAML passed. The installer preserved a backup of the prior skill. |
| Factory | Formatting, strict Clippy and eight Rust tests passed. The tests cover safe creation, sample references and search, source revision resolution, accessibility comparison and exact PNG differences. |
| Diagnostics | A valid fixture passed. Eleven negative fixtures triggered the intended diagnostics, including missing or duplicate keys, missing focus, invalid geometry, overlapping nodes and a Rune warning. |
| Generation | The new name tests cover `atlas` and a 40-character name starting with `z`. This catches the import-order issue found with `trail-desk`. Both workspace format checks passed. |
| Starter | The two core tests, two Studio runtime tests, six Field Notes tests and minimal switch test passed. The CLI replay exercised recovery. The five dashboard captures matched the reviewed images pixel for pixel. |
| Examples | All ten example scenes rendered headlessly and passed their declared controls. Inspected the renders for clipping, spacing and interactions represented by each named state. The HTML includes seven source files and all ten images. |

The runtime tests cover the dashboard at 420 and 840 points. Field Notes tests cover navigation and filtering at 400 and 800 points, keyboard movement in a 1,000-row table, comparison toggling, picker search and confirmation or dismissal. See [the interaction tests](../templates/desktop-app/crates/pulse-studio/examples/gallery/tests.rs).

### Installed workflow

The final installed `rf 0.2.0` created a fresh `trail-desk` project. Its fast check, locked API lookup and focused `issues` scene passed. The scene report contained exactly one capture. The renamed title, two affected rows and active filter were visible in the inspected PNG. All seven source modules returned by the installed CLI matched the repository files.

`rf package` ran full verification, captured all five dashboard scenes and built the Windows release. The verified archive contained the two executables, third-party notices and checksums. Extraction, SHA-256 validation, CLI replay and both version checks passed. The local archive SHA-256 was `551F37217C9B62C32AF35BB6AD03FC3734CF75E4A09B7F3710AF6045B55E5372`. The generated app also passed `rf gallery`.

### Optional HTML behavior test

After a full run, test the trusted local guide in a simulated DOM. The local check used Node 26 and jsdom 31.2.0. It passed search, sample navigation, scene selection, embedded source and image display, control details, a mocked clipboard write and the selection fallback.

```powershell
npm.cmd install --ignore-scripts --no-audit --no-fund --prefix build/gallery-test jsdom@31.2.0
node --test scripts/test-gallery.cjs
```

## Rune compatibility

The [starter pin](../templates/desktop-app/crates/pulse-studio/.rune-pin.json) is `8aff10c78deeaf4ed558d179a70cfb9a8c8eb007`. Use `rf upstream --json` to check GitHub again. The branch changes frequently. Reproduce a particular result with the full commit below.

For the standing pin policy and the deterministic consistency/drift check, see [docs/rune-pins.md](rune-pins.md).

At the 2026-12-19 audit, `python scripts/check-rune-pins.py --upstream-ref dev` reported internal consistency
`ok` and a drift warning: pin `8aff10c78deeaf4ed558d179a70cfb9a8c8eb007`, upstream `dev`
`4cba9d5a828c16cd4b6905a7cab3fcdac2c3848e`, 2106 commits ahead. No pin bump or Windows re-evaluation was run
in that change.

```powershell
rf trial a3d91292c808d924c3e4035d821904a421b9bb80
```

The trial creates two clean copies of the CLI's starter under `build/upstream/<run>`. Read `trial.json` there and `build/evidence.json`, `build/gallery.json` and `build/gallery.html` inside each copy. The trial updates the candidate through Rune's pin tooling. It leaves the working project's manifests, lockfiles and reviewed images untouched.

| Candidate | Observed on this host |
| --- | --- |
| [21bf9fb05801](https://github.com/anomalyco/rune/commit/21bf9fb05801486451eae0c6cef2dfba36eb44ee) | Both workspace checks, the scene contracts and all 15 pixel comparisons passed in the initial trial. |
| [a3d91292c808](https://github.com/anomalyco/rune/commit/a3d91292c808d924c3e4035d821904a421b9bb80) | The installed CLI tested a candidate 17 commits ahead of the pin. All 15 renders were identical. The added comparison of viewports, control names, roles, actions and bounds reported no differences. |

The upstream comparison used the same starter on each side. The final change to group generated Rust imports was checked separately in fresh scaffolds. Those two trials compared against the former `a431624` pin. The subsequent [`8aff10c` trial](https://github.com/anomalyco/rune/compare/a43162475f413393d37418984faef4b4059c534f...8aff10c78deeaf4ed558d179a70cfb9a8c8eb007) passed on Windows with five dashboard and twelve gallery scenes, zero changed pixels and no changed control contracts. The starter and components now use the tested commit. The newer [Windows accessibility changes](https://github.com/anomalyco/rune/blob/a3d91292c808d924c3e4035d821904a421b9bb80/changelog/unreleased/2026-12-13-a11y-motion-pacing-windows-uia-and-stage.md) also affect event timing during motion. Static accessibility trees cannot verify live Windows UI Automation event timing.

`rf api TextInput` found the Rune Kit control at the bundled revision. In the candidate workspace, `rf api try_from_stiffness_damping` found the function in the candidate's Rune Motion sources. A disposable project with mismatched lock and pin data failed lookup. `rf trial dev` rejected the branch name before creating a run.

## Round 2 compatibility review at `8aff10c`

The external app remains locked to `dbe04be`. [Existing app instructions](existing-apps.md) cover the workflow for both revisions.

| Field-test issue | What Rune already supplies | Factory coverage |
| --- | --- | --- |
| Controls hidden beneath panels | [Overflow warnings](https://github.com/anomalyco/rune/blob/8aff10c78deeaf4ed558d179a70cfb9a8c8eb007/crates/rune/src/runtime/elements/overflow.rs) detect parent and text overflow. Kit provides [MasterDetail](https://github.com/anomalyco/rune/blob/8aff10c78deeaf4ed558d179a70cfb9a8c8eb007/crates/rune-kit-core/src/shell/master_detail.rs) and `SplitView::main_min_width` for responsive panes. | Consume recognized warnings, then check later opaque panels separately, including on older captures. The fixture models the covered Venus button, its owning card and the inspector. |
| Native tests writing real data | Headless mode selects a rendering path. Application tests still control their own I/O. | Opt-in child data directories, a sentinel test and preflight guidance. |
| Visible focus and meaningful labels | [Rune transactions](https://github.com/anomalyco/rune/blob/8aff10c78deeaf4ed558d179a70cfb9a8c8eb007/crates/rune/src/el/tx/scroll.rs) support explicit scroll reveal. AccessKit reports actions and names. | The [standalone test](../templates/desktop-app/crates/pulse-studio/tests/focus_recovery.rs) checks actual keyboard actions, containment and typing after rejection. Offline analysis flags repeated state-only labels within a scope. |
| API and flag errors | The locked Rust source contains docs and configuration attributes. | Preserve the first paragraph, show local gates and a follow-up query, identify unknown flags before dispatch. |
| Repeated measurements | Rune provides scene, size, scale, theme and settling settings for headless output. | Preview a reviewed executable, record outcomes, remove raw trees, retain group members and refuse resolution credit for mismatched cases. |

The independent Round 2 report had 3,412 occurrences in 363 groups across 36 captures. The counts come from regrouping saved findings after cleanup of the raw trees. The separate [read-only replay](../benchmarks/openperipheral/README.md) exercises twelve matched pairs. For a portable capture smoke test use the [six-scene gallery matrix](existing-apps.md#preview-a-matched-capture-matrix) and inspect all 36 case statuses independently of any reported UI issues.

## Limits of the evidence

These checks run headlessly on one Windows host. They do not exercise a live desktop, screen reader, native clipboard, devices, other operating systems or a remote CI runner. The scene contracts cover explicitly selected accessibility nodes. Text clipping, contrast and overall visual quality still require human or agent inspection. The reports are local and unsigned. A passing template trial does not demonstrate compatibility for every downstream application.
