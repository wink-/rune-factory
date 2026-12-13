# Headless verification and delivery

## Factory apps

Keep `factory.json` in sync with the UI. Its `scenes` list must match the names registered in `AppSpec::scenes`. Its `controls` object maps stable keys to accessibility roles for named controls present in every scene. Add conditional controls to `byScene`, e.g. `{"empty":{"clear":"button"}}`. Use `separate` for pairs of keys that must never overlap, e.g. `[["headline","run"]]`. Declare unique visible keys. A modal may hide the rest of the tree. Rows outside a scroll viewport can be legitimate. Check those through interaction tests.

If a check fails, read the scene and key, inspect the named node and its actual bounds in logical points, then reproduce with `rf verify --scene <name>`. For a missing label or action check the control's inner node, disabled state and event handler. Fix an overflowing row by testing its minimum widths, shrink behavior and optional content. Recheck the breakpoint on both sides. Check both states of switches visually, especially the thumb against the inactive track in light mode.

From a trusted generated project root run `rf check` for logic changes or `rf verify` for both workspaces, version and Rune pins, replay, accessibility trees and all configured PNGs. Inspect `build/evidence.json` for mode, failure and paths. Open the screenshots and check actual results. `rf verify --no-render` covers offline tests when rendering is unavailable. Report the missing visual verification. Examples have their own report at `build/gallery.json` after `rf gallery`.

Compare two reviewed scene directories with `rf diff <baseline-dir> <current-dir>`. It compares exact decoded pixels. Match OS, renderer, fonts, size and scale before attributing a difference to code. A changed or missing scene needs review. Never refresh an approved baseline just to pass.

With a recent Factory CLI, use `rf inspect --scene overview --key theme --json` after a successful scene capture. Omit either filter as needed. It reads the last evidence locally, including declared roles, actions and state flags. A no-render run has no captured controls. Generated Studio tests can reuse `tests/support/mod.rs` to activate a named control by keyboard and check its focus or both switch transitions.

## Other Rune apps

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

Use `Runtime::accessibility_json()` for in-memory semantic assertions when a test needs no file or a temporary tree cannot be cleaned up. Inspect the actual role, accessible name, actions and visible bounds. A populated tree can still produce a blank canvas. Verify the rendered image separately.

If the debug renderer overflows the Windows main stack while runtime tests pass, compare the Factory Studio MSVC binary linker setting in `build.rs`. Keep it scoped to the affected binary. Check the executable profile, working directory and `cargo metadata` target directory before diagnosing stale renders.

## Delivery

Use the project's verified packaging script when a package is requested. Factory's `rf package` targets Windows and checks the archive by extraction. Check manifest versions, changelog, dependency notices, binary hashes and the extracted CLI replay. Publishing and merging are separate operations. Follow the repository's authorization and review rules.
