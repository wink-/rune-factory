# Pulse

A native Rust and Rune starter with an offline service dashboard. Run checks replays one synthetic sample. No localhost connection is made.

Use Rustup with the pinned toolchain, PowerShell 7.3+ and the Rune CLI from the revision in [the Studio pin](crates/pulse-studio/.rune-pin.json). On Windows use MSVC with Visual Studio C++ build tools.

| Task | Factory CLI | Standalone PowerShell |
| --- | --- | --- |
| Core tests and CLI replay | `rf check` | `./scripts/check.ps1 -Fast` |
| Both workspaces and all PNGs | `rf verify` | `./scripts/check.ps1` |
| One scene after running tests | `rf verify --scene issues` | `./scripts/check.ps1 -Scene issues` |
| Both workspaces without captures | `rf verify --no-render` | `./scripts/check.ps1 -NoRender` |
| Render component examples and package a local HTML guide | `rf gallery` | `./scripts/gallery.ps1` |
| Windows release ZIP | `rf package` | `./scripts/package.ps1` |

Read `build/evidence.json` for the latest mode, failure message, scene paths and verified controls. Compare reviewed scene sets with `rf diff <baseline-dir> <current-dir>`. A focused scene run covers just that scene. Run all scenes before delivery.

## Inspect a verified scene

After `rf verify`, use `rf inspect --scene overview --key theme --json`. Omit either filter to see more controls. The report includes declared keys, roles, known actions and state flags. It excludes names, input values, geometry-only nodes and screenshots. Keep keys free of personal data. Reports describe the capture, so rerun verification after editing. Fast, failed and no-render runs leave no inspectable scenes.

The [test helpers](crates/pulse-studio/tests/support/mod.rs) activate controls by role and name, verify their keys and focus, and check both switch transitions against the model and accessibility tree. See [the Studio tests](crates/pulse-studio/tests/ui_bounds.rs) and [the gallery's dialog checks](crates/pulse-studio/examples/gallery/tests.rs). Use offline fixtures for these tests because they invoke real handlers.

## Find and adapt components

`rf samples textinput` searches the installed examples. `rf sample library` prints the Rust module. Open the [gallery entry point](crates/pulse-studio/examples/gallery/main.rs) for shared state, navigation and overlays. [Interaction tests](crates/pulse-studio/examples/gallery/tests.rs) show how to exercise controls. The [minimal example](crates/pulse-studio/examples/minimal.rs) is self-contained. The gallery's chart feature is a dev dependency. Enable it on the normal Rune Kit Core dependency if the app will ship a chart.

`rf gallery` builds `build/gallery.html` and `build/gallery.json` from the local examples and [scene index](gallery.json). The guide embeds code, screenshots and tested bounds. Rebuild it after edits. Use `rf api TextInput` from this project root for source lines at the locked revision. Check any difference between that revision and the bundled samples before copying code.

### Data tables

In the gallery, open **Import history** to see the table with 1,000 sample rows, a filtered selection and an empty result. [datatable.rs](crates/pulse-studio/examples/gallery/datatable.rs) holds the reusable grid. [activity.rs](crates/pulse-studio/examples/gallery/activity.rs) supplies the columns, search and status filter.

Implement `Record` for your row type with a stable ID and comparisons on the underlying values. Store `DataTable::new(key, rows)` in app state. Use `DataTable::grid` with two state accessors and a cell renderer, add your `TableColumn` definitions and call `sort()` in the grid's `on_sort` callback. Call `filter` when the input changes. It reapplies the current order and preserves selected IDs, including rows outside the result.

## Describe what each scene must show

The [scene contract](factory.json) lists every registered scene. `controls` maps visible, unique accessibility keys to roles required in every scene. Put conditional controls in `byScene` under their scene name. The gallery uses this for the two dialog buttons. `separate` lists key pairs that must have disjoint bounds in all scenes. Use stable keys and leave intentionally scrolled or hidden items to runtime tests. The checks report missing labels, roles, actions, invalid geometry and Rune warnings. Inspect PNGs for contrast and clipped text.

## Adapt the starter

1. Replace the sample model in [core](crates/pulse-core/src/lib.rs) and its [CLI replay](crates/pulse-cli/src/main.rs).
2. Edit [Studio state](crates/pulse-studio/src/lib.rs), [theme](crates/pulse-studio/src/theme.rs), [components](crates/pulse-studio/src/components.rs) and [views](crates/pulse-studio/src/views.rs).
3. Keep [named scenes](crates/pulse-studio/src/main.rs), [expected controls](factory.json) and [runtime tests](crates/pulse-studio/tests/ui_bounds.rs) consistent with the new behavior.
4. Update both manifests and lockfiles for shared changes. Run the full check and inspect every relevant PNG. Review generated notices before distributing a package.
