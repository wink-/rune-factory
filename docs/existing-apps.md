# Rune Factory for an existing app

Start in the app's repository. Use [the installer](../README.md#install) or build this checkout with `cargo build --locked --release -p factory-cli` and invoke the resulting binary by full path. In PowerShell put Rustup first on PATH before invoking Cargo.

## Find the UI workspace

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
rf discover --json
rf doctor --project
rf adopt --dry-run
```

Discovery reads frozen Cargo metadata without fetching dependencies. It covers workspace members and looks for standalone manifests in immediate child directories, `crates/*` and `apps/*`. Pass a directory to `rf discover` or `rf doctor --project` to work from elsewhere. For deeper layouts use `--manifest-path path/to/ui/Cargo.toml`. Use `--bin editor` to narrow a selection.

The report includes the UI manifest, workspace, lockfile, resolved Rune SHA, bundled SHA, Kit dependencies, requested Rune features, binaries, literal scene names and check scripts. Script paths are absolute. Literal `scenes` arrays in binary entry points are detected. Imported or generated lists and feature-dependent dispatch need source review. Discovery never executes the app, build scripts or check scripts. Inspect the actual dispatch and offline setup before running any binary. Even an unrecognized help flag can open a window or contact the running instance.

Plain `rf doctor` checks installed Factory tools. Project mode checks whether Factory can resolve the app's canonical Rune lock and reports metadata errors. A different resolved revision is fine. Path dependencies, forks and ambiguous locks can need manual inspection. Discovery remains useful even when project diagnostics fail.

## Isolate test data

Before **any** baseline test, including the native gate, read test constructors, changes to demo mode, configuration and schema writers, child processes, service setup, global hotkeys and hardware tests. Check environment overrides and absolute paths. An offline scene does not imply that unit tests use temporary profiles.

Use Python 3.9+ and the scripts in this Factory checkout. From a trusted app, with `$factory` set to Factory's absolute path and `$rf` to the built CLI, run a reviewed gate in a child process. For example, an app with its own log override can remove it for this run.

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
python "$factory/scripts/isolated_test.py" --unset MY_APP_LOG -- pwsh -NoProfile -File scripts/check.ps1
python "$factory/scripts/isolated_test.py" -- "$rf" verify --manifest-path crates/editor/Cargo.toml
```

The wrapper redirects LOCALAPPDATA, APPDATA, XDG config, cache, data and state, and temporary directories to a fresh tree. Repeat `--data-env MY_APP_DATA` for application-specific directory variables or `--unset NAME` to drop inherited overrides. The parent environment stays intact. Temporary directories are removed on normal exit and handled errors. This leaves HOME, the working directory, platform APIs, absolute paths, hardware, services and network access available. Review code first and use mocks or a disposable machine when needed.

## Run native checks

For trusted code use an explicit manifest or an optional profile. Cargo can compile build scripts, fetch dependencies and write build output.

```powershell
rf check --manifest-path crates/editor/Cargo.toml
rf verify --manifest-path crates/editor/Cargo.toml --bin editor
```

The commands run `cargo check --locked` and `cargo test --locked` respectively. Existing-app verification runs tests without automatic screen capture. Use `--no-render` to make this explicit. Inspect the tests first. Keep the native project gate for mock services, extra workspaces or special flags. An explicit `rf verify --check-script scripts/check.ps1` runs that trusted PowerShell script with no Factory arguments.

`rf adopt --manifest-path crates/editor/Cargo.toml --dry-run` previews a profile. Omitting `--dry-run` creates only `.rune-factory.json` in the current directory, with a relative UI manifest and optional binary. It refuses to overwrite an existing file. Run `rf check` and `rf verify` there. Removing the profile undoes adoption. Factory-generated projects retain their existing script workflow. For read-only work skip adoption writes, builds and scripts.

## Look up an API before adapting a sample

```powershell
rf api El --manifest-path crates/editor/Cargo.toml --limit 5 --json
rf api El::focusable --crate rune-el --manifest-path crates/editor/Cargo.toml
rf api Cx --methods --crate rune-el --manifest-path crates/editor/Cargo.toml
rf api TextInput --crate rune-kit-core --manifest-path crates/editor/Cargo.toml
rf api Runtime::accessibility_tree --manifest-path crates/editor/Cargo.toml
rf api --diff dbe04be337a7072e7ed16dee5e01a266c13c2b87..8aff10c78deeaf4ed558d179a70cfb9a8c8eb007 --json
rf samples accessibility
rf sample accessibility --json
rf extras form --json
```

An adopted profile or a single excluded UI workspace can resolve the pin automatically. Explicit `--manifest-path` or `--rev <full-sha>` controls lookup. Sources come from Git objects in Cargo's cached checkouts. Plain identifier search covers Rune crates and examples. Use `--include-docs` for comment hits. Method lookup defaults to the `rune` crate. Use `--crate` to select another crate: at the pinned revision `El`, `Cx` and `Tx` are defined in `rune-el`, and Rune Kit's widgets such as `TextInput` in `rune-kit-core`. A plain identifier such as `El` needs no crate; it searches every Rune crate.

Method results include the first documentation paragraph, declared `cfg` and `cfg_attr` annotations on methods and their impl blocks, a source link and a suggested next lookup. The index does not evaluate build conditions. The offline index reads public inherent methods, free functions, named type declarations and recognized Rune setter and forwarding macros. API comparisons use two full cached SHAs. JSON includes source links, signatures, skipped files and change counts. `--limit N` limits each diff category. Conditional compilation, private modules, duplicate names, trait methods, re-exports, field changes, inline modules and other macros can affect the actual API. Verify the pinned implementation before claiming a breaking change.

Read the `requires` and `rev` fields of examples and components. The [standalone accessibility test](../templates/desktop-app/crates/pulse-studio/tests/accessibility.rs) exercises Tab and Enter with Rune accessibility enabled and no Kit. Gallery examples share template state and Rune Kit. Rune Extras modules can require additional shared helpers and features. Prefer the host's controls when integration requires a dependency migration.

## Preview a matched capture matrix

Review the precise executable, its offline scene data and its handling of every flag. Use a native binary with headless tooling enabled. Even an unsupported launch flag can start an interactive app. This explicit helper never builds or discovers a program. Set `$studio` to the absolute path of the reviewed executable and use a fresh output path. From the Factory root, this example uses six Field Notes scenes.

```powershell
$cases = @('--exe', $studio, '--rf', $rf, '--out', 'build/before',
    '--scenes', 'library', 'filtered', 'empty', 'activity', 'settings', 'picker',
    '--sizes', '820x680', '1180x740', '1440x860', '--themes', 'light', 'dark',
    '--scale', '1', '--settle', 'on')
python -B scripts/rune_capture.py @cases
# After reviewing all arguments, opt in explicitly.
python -B scripts/rune_capture.py @cases --run
```

Preview prints argument arrays and creates nothing. The run uses the same child data isolation and optional overrides as above. It invokes `--tree` and `--snap` separately per case. `--settle off` omits the settle flag. Use stable fixtures, fonts and rendering settings. The helper checks logical size, theme, scale and PNG dimensions and records each case in `manifest.json`. It stops on a bad case, marks pending work, refuses to overwrite a run, and removes temporary trees on exit or Ctrl+C. Check for leftover temporary data after a forced process termination.

A complete run keeps PNGs and an `audit.json` report. Exit 1 with a complete manifest means the audit found issues. Treat incomplete runs as failed measurements. Keep reports and screenshots private because keys, paths and rendered content may contain sensitive information. Repeat with `build/after` and the same inputs, then compare the reports and the pixels independently.

```powershell
& $rf audit compare build/before/audit.json build/after/audit.json --reports --json
& $rf diff build/before/png build/after/png --json
```

## Examine captures without running the application

Use existing evidence or the host's verified offline tooling. Keep artifacts in dedicated directories. Clean up temporary trees after use. JSON filenames supply scene IDs.

```powershell
rf inspect --tree captures --scene settings --key mute --json
rf audit accessibility --tree captures/settings.json
rf audit layout --tree captures
rf audit all --tree captures --group --json
rf audit group previous-audit.json --json
rf audit contrast --tree captures
rf verify --tree captures --json
rf audit compare before/trees after/trees --json
rf diff before/png after/png --intersection --json
```

`rf inspect --tree` lists enabled controls with keys, roles, bounds, a named flag and selected actions and states. It omits raw names, text and input values. Keys and paths can still contain private information. Review reports before sharing. Plain `rf inspect` retains the declared-control contract for generated apps.

| Audit | Interpretation |
| --- | --- |
| Accessibility | Checks names, focus actions, generic roles, switch and radio state, and keyed focusable controls missing semantics. Disabled and inert controls are excluded. Repeated state-only names such as On and Off within a single unnamed context trigger a low-severity finding. Give each switch a caption and expose its checked state separately. Try `rf sample focus-recovery` for Tab, Shift+Tab, immediate scroll reveal and typing after rejection. Exercise actual Tab order and activation separately. |
| Layout | Checks horizontal bounds with a 1.5-point tolerance, zero-sized or fully offscreen interactive elements, duplicate keys and possible sibling overlap. Uses recognized Rune overflow warnings when available. A possible occlusion reports the control, owner, later opaque panel and intersection when the center is covered. Scroll boundaries, dialogs and declared floating layers reduce false positives. Order is inferred from the dump. Partial coverage, ambiguous clipping and z-order require review. Verify clipping and scroll reachability visually. |
| Contrast | Estimates text contrast over known solid ancestor fills in paint order, including simple alpha blending. Uses [WCAG text thresholds](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) of 4.5 for normal text and 3 for large text. Unknown backgrounds and unsupported effects can be skipped. Inspect `contrast_checked` and `contrast_skipped`. These estimates cannot establish compliance. |
| Compare | Pairs JSON files by stem. Matches finding kind, key and partner, preserving repeated occurrences. Missing scenes and different capture conditions cannot earn resolutions. Moving unkeyed content or changing identifiers can affect matches. Check individual reports for severity changes. Viewport, scale, system-theme, scene or settle changes captured in the inputs need review. |

`--group` preserves every finding in the JSON scene lists. Each group contains a count and `[scene, zero_based_finding_index]` references, sorted by frequency. `rf audit group REPORT` regroups an existing `audit all --json` report without raw trees. Grouping alone is a read operation. Compare only reports from the same audit version. Older reports may lack scale and theme metadata.

`rf audit all` and `rf verify --tree` run all three checks. An audit returns exit 1 for findings. Comparison returns 1 for new findings, unmatched captures or mismatched conditions. Unresolved issues can remain in a passing comparison. Zero counts are omitted. PNG diff compares decoded pixels exactly. Missing or extra images fail by default. Intersection mode reports both lists and requires at least one shared pair. Changed or resized pairs still fail. Parse JSON on stdout even on exit 1. Invalid arguments or unreadable input may produce only a diagnostic on stderr.

See the [OpenPeripheral benchmark](../benchmarks/openperipheral/README.md) for an external application with an independent UI workspace.
