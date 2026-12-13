# Changelog

## Unreleased

- Updated Rune and Kit to `8aff10c`. The standalone `tests/focus_recovery.rs` exercises keyboard traversal, scrolling and validation recovery.

- Added an offline Tab and Enter test using Rune's typed accessibility tree in Studio. Run `rf sample accessibility` to read the standalone test.

- Include the starter's MIT license in generated projects and verified release archives.

- Added keyboard and accessible-state test helpers for the dashboard and preferences dialog. Studio now uses `serde_json` in tests. Scene evidence records accessibility states for `rf inspect`.

- Restored keyboard focus to the import search field after clearing filters. The gallery now types again immediately after both clear actions.

- Added a reusable `DataTable<R>` example. Import history supports live search, status filters, resizable columns and multi-selection across sorts and filters.
- Added a searchable offline gallery, examples for search, tables, charts and dialogs, and runtime tests for the controls.
- Added targeted scene checks with bounds, separation and accessibility diagnostics.

## 0.1.0

- Added the offline Pulse service monitor, replay CLI and five headless scenes.
