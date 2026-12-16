# Rune component catalog

The links below lead to the Rust sources built by the verification script. The [minimal example](../templates/desktop-app/crates/pulse-studio/examples/minimal.rs) starts with a single switch. [Pulse](../templates/desktop-app/crates/pulse-studio/src/views.rs) combines state, a theme and several components into one desktop view.

## Rune Extras

Use [Rune Extras](../components/README.md) for a library dependency with tested models and views. `rf extras` lists the fourteen components and shared helpers. Use `rf extras grid --json` to see the API, source, native primitives and limits. The [pinned API audit](../components/README.md#pinned-rune-audit) distinguishes built-in behavior from each adaptation. The [second application](../components/evaluation/README.md) exercises the public API in a print shop.

The advanced grid supports column layouts, validated edits, search, predicates, stable selection and copying visible rows. Compare [services, transactions and inventory](../components/showcase/src/records.rs) with [print orders](../components/evaluation/press/orders.rs). For a fully portable example embedded in every starter, use the Field Notes data table below.

## Field Notes

Use `rf samples <words>` to search the installed examples by prefix, including function names and types. Try `rf samples on_sort`. `rf sample activity` prints the source and `rf sample activity --json` includes its revision and path. In a Factory project, run `rf gallery` to inspect the local versions in `build/gallery.html`. Each example links a scene to the Rust that produced it. See [the scene index](../templates/desktop-app/gallery.json) for the expected controls.

| Example ID | Source | Behavior to reuse |
| --- | --- | --- |
| `navigation` | [main.rs](../templates/desktop-app/crates/pulse-studio/examples/gallery/main.rs) | Shared state, responsive segmented navigation and overlay host |
| `library` | [library.rs](../templates/desktop-app/crates/pulse-studio/examples/gallery/library.rs) | Filter 64 notes, save a row by ID and clear an empty result |
| `datatable` | [datatable.rs](../templates/desktop-app/crates/pulse-studio/examples/gallery/datatable.rs) | Reuse a virtual grid with typed records, stable row IDs and filtered indices |
| `activity` | [activity.rs](../templates/desktop-app/crates/pulse-studio/examples/gallery/activity.rs) | Search 1,000 imports, filter by status, resize columns and sort without losing selected IDs |
| `trends` | [trend.rs](../templates/desktop-app/crates/pulse-studio/examples/gallery/trend.rs) | Compare two series and track hover with the Kit Core `chart` feature |
| `preferences` | [preferences.rs](../templates/desktop-app/crates/pulse-studio/examples/gallery/preferences.rs) | Search a picker, confirm a reset or dismiss with Escape |
| `tests` | [tests.rs](../templates/desktop-app/crates/pulse-studio/examples/gallery/tests.rs) | Drive actual controls through mouse and keyboard events at 400 and 800 points |
| `minimal` | [minimal.rs](../templates/desktop-app/crates/pulse-studio/examples/minimal.rs) | Standalone switch with a keyboard test |

All modules except `minimal` form one example. Read the entry point for the imports, shared state and theme. The dashboard does not need the chart feature in its release build. To use the chart in your app, enable it on the normal Kit Core dependency.

| Library | Activity |
| --- | --- |
| ![Searchable trail notes](gallery/library.png) | ![Import table with search and status filters](gallery/imports.png) |
| **Trends** | **Reset dialog** |
| ![Two weekly series](gallery/trends.png) | ![Modal confirmation](gallery/confirm.png) |

### Try the data table

In Field Notes, choose **Activity**, search for `camera` and select **Review**. Click **Files** twice to sort numerically from largest to smallest. Select a row and use Shift+Down to extend the selection. Changing the filter leaves those IDs selected and shows how many are hidden. **Clear filters** restores all imports after an empty search.

See the [filtered selection](gallery/imports-review.png) and [empty result](gallery/imports-empty.png). To use your own records, follow the [data table guide](../templates/desktop-app/README.md#data-tables). The `datatable` module only needs Rune Kit Core. The `activity` example also uses the trail names from `library` and the shared gallery state.

## Pulse

| Pattern | Source | What to reuse |
| --- | --- | --- |
| Switch and keyboard activation | [minimal.rs](../templates/desktop-app/crates/pulse-studio/examples/minimal.rs) | Named scenes, explicit focus, space key and state assertion |
| Theme | [Theme::new](../templates/desktop-app/crates/pulse-studio/src/theme.rs) | Neutral Rune Kit palette, legible inactive tracks and semantic colors |
| Status badge | [status](../templates/desktop-app/crates/pulse-studio/src/components.rs) | A label and a colored dot that convey the same state |
| Latency history | [latency_history](../templates/desktop-app/crates/pulse-studio/src/components.rs) | Relative bars, slow samples and missing observations |
| Responsive service row | [service_row](../templates/desktop-app/crates/pulse-studio/src/views.rs) | Stable item key, growing name, tabular numbers and optional history |
| Filtering and recovery | [view and summary](../templates/desktop-app/crates/pulse-studio/src/views.rs) | Kit controls, filtered rows, empty result and reset |
| Interaction and layout | [ui_bounds.rs](../templates/desktop-app/crates/pulse-studio/tests/ui_bounds.rs) | Tap real controls and check bounds at 420 and 840 points |

## Inspect the states

| Overview | Light theme |
| --- | --- |
| ![Overview](images/overview.png) | ![Light theme](images/light.png) |
| **Issues only** | **After recovery** |
| ![Two affected services](images/issues.png) | ![All services healthy](images/recovered.png) |

[Empty filtered result](images/clear.png) shows the state after selecting Issues only and running checks.

## Add a sample

1. Check the pinned Rune Kit and its gallery for a suitable control. Compose the smallest useful example in Studio. Keep reusable pieces independent of the sample data source.
2. Mount it in a deterministic scene or a standalone example. Use stable keys and meaningful names. For Pulse, synchronize [scene registration](../templates/desktop-app/crates/pulse-studio/src/main.rs) with [factory.json](../templates/desktop-app/factory.json).
3. Prove an interaction or layout property with an offline runtime test. For standalone examples, use an explicit `[[example]]` with `test = true` to run their tests during the workspace gate.
4. Update [gallery.json](../templates/desktop-app/gallery.json), [the embedded file list](../crates/factory-cli/src/new.rs) and the [skill index](../.agents/skills/rune-builder/references/components.md). Run the full repository gate, inspect the new PNGs and link the reviewed result here.

To render the small example from the repository root on Windows, use a known headless scene.

```powershell
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$studio = 'templates/desktop-app/crates/pulse-studio'
cargo build --locked --manifest-path "$studio/Cargo.toml" --example minimal
& "$studio/target/debug/examples/minimal.exe" --snap "$studio/target/muted.png" --scene muted
```
