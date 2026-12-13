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
rf api El::focusable --manifest-path crates/editor/Cargo.toml
rf api Cx --methods --manifest-path crates/editor/Cargo.toml
rf api Runtime::accessibility_tree --manifest-path crates/editor/Cargo.toml
rf api --diff dbe04be337a7072e7ed16dee5e01a266c13c2b87..a43162475f413393d37418984faef4b4059c534f --json
rf samples accessibility
rf sample accessibility --json
rf extras form --json
```

An adopted profile or a single excluded UI workspace can resolve the pin automatically. Explicit `--manifest-path` or `--rev <full-sha>` controls lookup. Sources come from Git objects in Cargo's cached checkouts. Plain identifier search covers Rune crates and examples. Use `--include-docs` for comment hits. Method lookup defaults to the `rune` crate. Use `--crate rune-kit-core` to select another crate.

The offline index reads public inherent methods, free functions, named type declarations and recognized Rune setter and forwarding macros. API comparisons use two full cached SHAs. JSON includes source links, signatures, skipped files and change counts. `--limit N` limits each diff category. Conditional compilation, private modules, duplicate names, trait methods, re-exports, field changes, inline modules and other macros can affect the actual API. Verify the pinned implementation before claiming a breaking change.

Read the `requires` and `rev` fields of examples and components. The [standalone accessibility test](../templates/desktop-app/crates/pulse-studio/tests/accessibility.rs) exercises Tab and Enter with Rune accessibility enabled and no Kit. Gallery examples share template state and Rune Kit. Rune Extras modules can require additional shared helpers and features. Prefer the host's controls when integration requires a dependency migration.

## Examine captures without running the application

Use existing evidence or the host's verified offline tooling. Keep artifacts in dedicated directories. Clean up temporary trees after use. JSON filenames supply scene IDs.

```powershell
rf inspect --tree captures --scene settings --key mute --json
rf audit accessibility --tree captures/settings.json
rf audit layout --tree captures
rf audit contrast --tree captures
rf verify --tree captures --json
rf audit compare before/trees after/trees --json
rf diff before/png after/png --intersection --json
```

`rf inspect --tree` lists enabled controls with keys, roles, bounds, a named flag and selected actions and states. It omits raw names, text and input values. Keys and paths can still contain private information. Review reports before sharing. Plain `rf inspect` retains the declared-control contract for generated apps.

| Audit | Interpretation |
| --- | --- |
| Accessibility | Checks names, focus actions, generic roles, switch and radio state, and keyed focusable controls missing semantics. Disabled and inert controls are excluded. Exercise actual Tab order and activation separately. |
| Layout | Checks horizontal bounds with a 1.5-point tolerance, zero-sized or fully offscreen interactive elements, duplicate keys and possible sibling overlap. Recognized scroll directions and explicit floating layers reduce false positives. Verify clipping and scroll reachability visually. |
| Contrast | Estimates text contrast over known solid ancestor fills in paint order, including simple alpha blending. Uses [WCAG text thresholds](https://www.w3.org/WAI/WCAG22/Understanding/contrast-minimum.html) of 4.5 for normal text and 3 for large text. Unknown backgrounds and unsupported effects can be skipped. Inspect `contrast_checked` and `contrast_skipped`. These estimates cannot establish compliance. |
| Compare | Pairs JSON files by stem. Matches finding kind, key and overlap partner. Moving unkeyed content or changing identifiers can affect matches. Check individual reports for severity changes. Viewport, scale or system-theme changes need review. |

`rf audit all` and `rf verify --tree` run all three checks. An audit returns exit 1 for findings. Comparison returns 1 for new findings, unmatched captures or mismatched conditions. Unresolved issues can remain in a passing comparison. Zero counts are omitted. PNG diff compares decoded pixels exactly. Missing or extra images fail by default. Intersection mode reports both lists and requires at least one shared pair. Changed or resized pairs still fail. Parse JSON on stdout even on exit 1. Invalid arguments or unreadable input may produce only a diagnostic on stderr.

See the [OpenPeripheral benchmark](../benchmarks/openperipheral/README.md) for an external application with an independent UI workspace.
