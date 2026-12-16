# Headless verification and delivery

## Factory apps

Keep `factory.json` in sync with the UI. Its `scenes` list must match the names registered in `AppSpec::scenes`. Its `controls` object maps stable keys to accessibility roles for named controls present in every scene. Add conditional controls to `byScene`, e.g. `{"empty":{"clear":"button"}}`. Use `separate` for pairs of keys that must never overlap, e.g. `[["headline","run"]]`. Declare unique visible keys. A modal may hide the rest of the tree. Rows outside a scroll viewport can be legitimate. Check those through interaction tests.

If a check fails, read the scene and key, inspect the named node and its actual bounds in logical points, then reproduce with `rf verify --scene <name>`. For a missing label or action check the control's inner node, disabled state and event handler. Fix an overflowing row by testing its minimum widths, shrink behavior and optional content. Recheck the breakpoint on both sides. Check both states of switches visually, especially the thumb against the inactive track in light mode.

From a trusted generated project root run `rf check` for logic changes or `rf verify` for both workspaces, version and Rune pins, replay, accessibility trees and all configured PNGs. Inspect `build/evidence.json` for mode, failure and paths. Open the screenshots and check actual results. `rf verify --no-render` covers offline tests when rendering is unavailable. Report the missing visual verification. Examples have their own report at `build/gallery.json` after `rf gallery`, which also regenerates the guide after changing gallery examples.

Compare two reviewed scene directories with `rf diff <baseline-dir> <current-dir>`. It compares exact decoded pixels. Match OS, renderer, fonts, size and scale before attributing a difference to code. A changed or missing scene needs review. Never refresh an approved baseline just to pass.

With a recent Factory CLI, use `rf inspect --scene overview --key theme --json` after a successful scene capture. Omit either filter as needed. It reads the last evidence locally, including declared roles, actions and state flags. A no-render run has no captured controls. Generated Studio tests can reuse `tests/support/mod.rs` to activate a named control by keyboard and check its focus or both switch transitions.

## Other Rune apps

Before **any** baseline, check actual constructors, test setup, demo overrides, config and schema writes, devices, global shortcuts, services and child processes. For a reviewed project, set `$factory` to the Factory checkout and run `python "$factory/scripts/isolated_test.py" -- pwsh -NoProfile -File scripts/check.ps1` from the app. This gives the child private LOCALAPPDATA, APPDATA, XDG and temporary directories. Add `--data-env MY_APP_DIR` for other data roots or `--unset MY_APP_LOG` before `--`. HOME, absolute paths, devices and network remain accessible. Use mocks and inspect the actual writers.

For reviewed headless binaries, `python -B "$factory/scripts/rune_capture.py" --help` explains the opt-in matrix and preview. Audit scene sets with `rf audit all --tree DIR --group --json`. Check each frequent group through its scene and index references. Inspect panels hiding controls even if window bounds pass. For keyboard testing see `rf sample focus-recovery`. Use Tab in both directions, check full viewport containment and type immediately after invalid input returns focus.

Inspect the app entry point and Cargo features first. Debug builds of the standard Rune runner include headless tools. Release binaries need explicit `tooling` or the app may ignore the flags and open a window. Use only confirmed offline entry points. If unknown, stick to runtime tests. On Windows prepend Rustup as in [workspaces](workspaces.md).

For a graph or other view that adjusts its geometry after measurement, inspect the first frame and the settled result. On the tested Rune pin, `--snap out.png --scene workflow --size 480x600 --settle` includes the camera fit scheduled by `on_layout_tx`. Check every node's screen rectangle after settling in Runtime. Merely asserting the canvas width missed two cropped endpoints.

For a known headless executable, use the app's declared scene name. This PowerShell pattern consumes and removes the temporary tree even after a failure.

```powershell
$exe = (Resolve-Path './target/debug/my-app.exe').Path
$scene = 'overview'
$PSNativeCommandUseErrorActionPreference = $true
$ErrorActionPreference = 'Stop'
& $exe --list-scenes
$tmp = [IO.Path]::GetTempFileName()
try {
    & $exe --tree $tmp --scene $scene
    $tree = Get-Content -LiteralPath $tmp -Raw | ConvertFrom-Json -AsHashtable -Depth 100
    $tree.accessibility
} finally {
    Remove-Item -LiteralPath $tmp -Force
}
& $exe --snap ./target/overview.png --scene $scene
```

Check `Runtime::new` with an explicit window size, theme and scale. Call `frame(0.0)` before hit testing. Use `find(key)`, pointer down/up at the returned point, advance frames and settle. Assert both state and the resulting keyed nodes. `presented(key).0` on the unwrapped result is the displayed rectangle in logical points. Check containment, non-overlap and reachability. For keyboard controls, check focus and activation with the pinned Rune key API.

For a keyboard-only test, place focus with `rt.try_focus_by_role(role, name)` and assert `tx.focus_within(key)`. It fails when a control has no accessible name or cannot take focus, which is a finding in itself. Programmatic `tx.focus` does not scroll, so Tab to a control to prove it is reachable and revealed. `ui.update` returns nothing: capture what a `Tx` query reads into a variable. From Git Bash, set `[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)` before running the PowerShell checks, or a label containing `·` is reported as stale.

Use `rf sample accessibility` for a complete offline Tab and Enter test. With Rune accessibility enabled, a typed assertion can use `let tree = rt.accessibility_tree();` and `assert!(tree.nodes.iter().any(|(_, n)| n.role() == rune::accesskit::Role::Switch));`. Verify the specific label, actions, bounds and resulting state too. Alternatively use `let json = rt.accessibility_json();`. Type inference works without importing another crate. Add a direct test dependency if naming `serde_json::Value` or using that crate's macros.

Run `rf inspect --tree capture.json --key mute --json` on an existing capture. Use `rf audit accessibility`, `rf audit layout` or `rf audit contrast` with `--tree <path>`. Compare matched directories with `rf audit compare before after --json`. Review suspected overlap, scroll reachability and text contrast in actual PNGs. A focus action alone cannot prove a keyboard path. A populated tree can still produce a blank canvas.

For a theme change, a single frame may show interpolated colors. Advance a frame to apply the action, call `rt.settle_all()`, then advance another frame before asserting the final fill. Use `--settle` on supported offline captures. Use `tx.instant()` in a handler only when the product should switch immediately. Keep intended animations and test intermediate frames separately.

If the debug renderer overflows the Windows main stack while runtime tests pass, compare the Factory Studio MSVC binary linker setting in `build.rs`. Keep it scoped to the affected binary. Check the executable profile, working directory and `cargo metadata` target directory before diagnosing stale renders.

## Delivery

Use the project's verified packaging script when a package is requested. Factory's `rf package` targets Windows and checks the archive by extraction. Check manifest versions, changelog, dependency notices, binary hashes and the extracted CLI replay. Publishing and merging are separate operations. Follow the repository's authorization and review rules.
