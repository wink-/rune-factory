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

## Verified at `d8452f85`, Dec 19 2026

The pin moved from `8aff10c` to `d8452f85de5887ea20a6bed4a20c79f641682170` in two steps: first on GitHub-hosted runners, then with the
re-evaluation gate of [docs/rune-pins.md](rune-pins.md#re-evaluation-gate-windows-after-a-bump) on one Windows
machine with a GPU. The full report of the second step is the [Stage B comment on issue #2](https://github.com/wink-/rune-factory/issues/2#issuecomment-7874338795).

| Host | Value |
| --- | --- |
| Operating system | Windows 11 Home, build 26300, x64 |
| Processor | AMD Ryzen 7 5700X (8 cores, 16 threads) |
| Graphics | AMD Radeon RX 6600 XT, driver 32.0.21045.35002. The gate does not print the adapter it picks, and no adapter fallback appeared in any log |
| Tools | Rust 1.99.1 (rustc 58cf8f9c3), cargo 1.99.1, PowerShell 7.6.11, Python 3.13.17 with PyYAML 6.0.5, Node 26.12.1, Chrome 159.0.8154.59 |
| Screen reader | none running |
| Checkout | the branch that carried this change before the golden images and this record were added; its files are those of the first two commits of this change |

### On GitHub-hosted runners

| `rune pins sync --rev <pin>` in the Studio workspace and in `components`, then `rune pins check` | GitHub-hosted Windows, on a copy of `main` at `933508a` | Both exit 0; the five `[patch.crates-io]` entries were removed and `required_patches` is `[]`; "Rune pins agree" |
| fmt, `cargo check --workspace --all-targets`, clippy `-D warnings` and tests, for the root, `components` and the Studio | GitHub-hosted Windows | All pass (components 101 tests, the Studio 17) |
| `scripts/check.ps1 -NoRender`, then `scripts/install.ps1` and `scripts/check-installed.ps1` | The `Factory checks` workflow, Windows job | Pass |
| `scripts/check-web.ps1 -Setup` and `scripts/check-grid-element.ps1 -Setup -Quick` | The `Factory checks` workflow, browser job, headless Chromium on the cpu renderer | Pass; `app` and `app-webgl` are 22.9 MB raw each, against 18.3 and 20.7 MB at `8aff10c` |
| Pin consistency and upstream drift | The `pins` job | Pass |

### On the Windows machine, in the order of the gate

| Step | Command | Exit | Time | Outcome |
| --- | --- | --- | --- | --- |
| 1 | `cargo +1.99.1 install --locked --git … --rev <pin> rune-cli` | 0 | 98 s | `rune 0.0.1 (d8452f85de58)` |
| 2 | `cargo install --locked --path crates/factory-cli` | 0 | 19 s | `rf 0.3.4` with the embedded pins |
| 3 | `rf doctor --json` | 0 | 1 s | every tool `ok` |
| 4 | `pwsh -NoProfile -File scripts/check.ps1 -NoRender` | 0 | 502 s | the template `mode=offline status=passed`; the generated app's offline check; keyboard 22/22. A first attempt exited 1 because PyYAML was missing; installed, rerun |
| 5 | `pwsh -NoProfile -File scripts/check.ps1` | 0 | 333 s | the template `mode=full status=passed`, 5 scenes; the generated app the same; keyboard 22/22; the component gallery with 8 sources and 12 PNGs |
| 6 | `pwsh -NoProfile -File scripts/check-components.ps1 -FactoryCli <full path to rf.exe>` | 0 | 352 s | `build/components.json` has `rendered: true`, 37 scenes and 17 reuse checks; `components.html` links 54 renders. The script takes the full path of `rf.exe`, not a name to look up on `PATH` |
| 7 | `rf demo desk-watch` | 0 | 89 s | `mode=scene status=passed`, the overview scene |
| 8 | `rf demo desk-watch --no-render` | 0 | 46 s | `mode=offline status=passed`. A first attempt exited 1 because step 7 had left its project in the repository root; moved, rerun |
| 9 | `rf trial <pin>`, with `rf` built from this change | 0 | 148 s | both sides at the new pin: `status: passed`, no changed control, no changed pixel on any scene |
| 10 | `pwsh -NoProfile -File scripts/check.ps1 -CompareImages` | 1, as expected before the re-baseline | 192 s | 5 scenes changed, 0 missing, 0 extra; see below |
| 11 | `python scripts/check-rune-pins.py --upstream-ref dev`, then `rf upstream --json` | 0 | 4 s | pins consistent; upstream `dev` 21 commits ahead, a drift warning |
| 12 | `node --test scripts/test-gallery.cjs` (jsdom) | 0 | 7 s | 1 test passed |
| 13 | `scripts/build-web.ps1 -Setup`, then `scripts/check-web.ps1 -SkipBuild -Setup -Browser chrome` | 0 | 366 s | Chrome on WebGPU: the interaction, snapshot, malformed-response and Workbench checks at 1,000, 10,000 and 100,000 rows, and the cpu and no-WebGPU cases. `app` is 22,945,604 bytes raw (8,678,926 gzipped) and `app-webgl` 22,969,561 (8,685,265) |
| 14 | `pwsh -NoProfile -File scripts/check.ps1 -CompareImages`, after the golden images were replaced | 0 | 789 s | 0 of 2,069,760 pixels changed in each of the five pairs; no missing or extra pair; the rendered evidence `mode=full status=passed`, 5 scenes |

### The before/after trial could not run

`rf trial` compares the starter that the installed `rf` embeds with the same starter re-pinned to the commit it is
given. For a picture across the two pins, `rf` was built from `main` (`933508a`, pin `8aff10c`) and given the new
commit. The baseline rendered and passed (5 scenes, 12 gallery scenes). The re-pinned candidate stopped in
`cargo clippy`, because the starter of `main` does not compile at the new pin: the errors are the ones this change
fixes (`rune::accesskit` no longer exists, `Runtime::accessibility_json()` returns `rune_json::Value`, and Rune
Kit's table items are behind the `table` feature). `trial.json` records `status: failed`, `stage: candidate
evidence`. That is a limit of the method when a pin change needs source changes in the starter, not a rendered
defect. No trial was run by a method that carries those changes. Two such methods exist since, and neither has
run on this host for this pin: `rf trial <pin> --starter-patch FILE` applies the branch's diff of the starter to
the candidate before it is repinned, and `rf trial --compare BEFORE AFTER` compares two app folders that were
built earlier. See [rune-pins.md](rune-pins.md#re-evaluation-gate-windows-after-a-bump).

In its place, the baseline renders of that run (the starter at `8aff10c`) were compared by hand with the candidate
renders of step 9: the same 5 evidence and 12 gallery scenes, no change in any viewport or declared control, and
pixel differences on text glyph edges only. The five template images differ by the counts of the golden comparison
below; the twelve gallery images by 96 to 5,313 pixels each, with a largest channel difference of 15. This is a
supplementary comparison, not a passing trial.

### Golden comparison and re-baseline

`rf diff` against `docs/images` before the re-baseline: 5 scenes changed, 0 missing, 0 extra. Each pair was opened
side by side with a difference overlay. Over 99.3% of the changed pixels differ by 1 to 4 levels, the largest
connected difference is 18 pixels, and every mark lies on a text glyph edge: text antialiasing and sub-pixel
placement, nothing else. No clipping, overlap, moved control or theme colour change was found.

| Pair | Changed pixels | Of 2,069,760 | Largest channel difference | Classification |
| --- | ---: | ---: | ---: | --- |
| `clear` | 1,958 | 0.095% | 17 | expected |
| `issues` | 2,356 | 0.114% | 17 | expected |
| `light` | 3,782 | 0.183% | 17 | expected |
| `overview` | 3,698 | 0.179% | 17 | expected |
| `recovered` | 3,637 | 0.176% | 17 | expected |

The five images in `docs/images` were then replaced by the renders of this run, in a commit of their own that names
this host. `scripts/check.ps1 -CompareImages` was rerun on the same host with the re-baselined tree: exit 0 after
789 s, with 0 of 2,069,760 pixels changed in each of the five pairs and no missing or extra pair. The rerun is the
[follow-up on issue #2](https://github.com/wink-/rune-factory/issues/2#issuecomment-7876283159).

### What was looked at, and what was not

- Risk areas from upstream's own failing tests at this commit, in Kit's table, switch, scroll bar and tree controls:
  not reproduced here. The gate's tests pass (54 showcase tests, 19 Print Desk tests, keyboard 22/22, 37 component
  scenes and 17 reuse checks), and these controls were inspected in the renders: the data grid, the tree, the
  switch, the query builder, the wizard and the Kanban board. Upstream's tests themselves were not run.
- Images viewed side by side: the five template pairs, two gallery pairs (`library`, `activity`) and the component
  captures named above. Not every PNG was viewed.
- Accessibility tree: the role, name and state assertions and the accessibility tests pass. No screen reader was
  driven, and nothing read the tree through the UI Automation bridge.
- Web: the checks ran in Chrome on WebGPU. The focus proxy was exercised by those checks, not inspected node by
  node, and nobody tabbed through the page by hand.
- Not exercised: an interactive window, the tray, `rune dev`, the jump list, native menus, the clipboard, DPI and
  multi-monitor placement.
- One host, one GPU and one driver. A lean feature set is a separate decision. The `app-webgl` variant was retired after this run: at this pin it was the same build by another name.
- The two `cargo install` steps of the gate replace the machine's global `rune` and `rf` for every checkout on it.

## Rune compatibility

The [starter pin](../templates/desktop-app/crates/pulse-studio/.rune-pin.json) is `d8452f85de5887ea20a6bed4a20c79f641682170`, verified on 2026-12-19 as recorded above. The records below are for earlier pins. Use `rf upstream --json` to check GitHub again. The branch changes frequently. Reproduce a particular result with the full commit below.

For the standing pin policy and the deterministic consistency/drift check, see [docs/rune-pins.md](rune-pins.md).

At the 2026-12-19 audit, `python scripts/check-rune-pins.py --upstream-ref dev` reported internal consistency
`ok` and a drift warning: pin `8aff10c78deeaf4ed558d179a70cfb9a8c8eb007`, upstream `dev`
`4cba9d5a828c16cd4b6905a7cab3fcdac2c3848e`, 2106 commits ahead. No pin bump or Windows re-evaluation was run
in that change. The pin was refreshed later the same day; see the section above.

```powershell
rf trial a3d91292c808d924c3e4035d821904a421b9bb80
```

The trial creates two clean copies of the CLI's starter under `build/upstream/<run>`. Read `trial.json` there and `build/evidence.json`, `build/gallery.json` and `build/gallery.html` inside each copy. The trial updates the candidate through Rune's pin tooling. It leaves the working project's manifests, lockfiles and reviewed images untouched.

For a pin that needs changes in the starter, pass them with `--starter-patch FILE`, a `git diff --binary <base>..<head> -- templates/desktop-app` of the branch, with `rf` built from `<base>`: the candidate is patched and then repinned. `rf trial --compare BEFORE AFTER` compares two app folders that were built earlier, and builds nothing. Across two pins the comparison is a report to read: it fails on any changed pixel.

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
The `d8452f85` record above has the same limits: one host and one GPU, no screen reader, and a before/after trial that did not run.
