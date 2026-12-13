use super::*;
use datatable::Record;
use rune::{Env, Key, KeyEvent, Runtime};
use rune_kit_core::SortDir;

#[path = "../../tests/support/mod.rs"]
mod support;

fn runtime(page: usize, width: f32) -> Runtime<State> {
    let mut rt = Runtime::new(
        State {
            page,
            ..Default::default()
        },
        view,
        (width, 554.0),
        Env::new(true, 1.0),
    );
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<State>) {
    rt.frame(0.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
}

fn tap(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn key(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent::from(key));
    settle(rt);
}

fn type_text(rt: &mut Runtime<State>, query: &str) {
    for ch in query.chars() {
        key(rt, Key::Text(ch.to_string()));
    }
}

#[test]
fn filter_preserves_row_identity_and_recovers_from_empty() {
    for w in [400.0, 800.0] {
        let mut rt = runtime(0, w);
        tap(&mut rt, "search");
        type_text(&mut rt, "CEDAR");
        assert!(rt.find("save-0").is_none());
        tap(&mut rt, "save-1");
        assert!(rt.state.library.saved.contains(&1));
        tap(&mut rt, "search");
        type_text(&mut rt, "z");
        assert!(rt.find("no-results").is_some());
        tap(&mut rt, "clear");
        assert!(rt.find("save-0").is_some() && rt.state.library.saved.contains(&1));
    }
}

#[test]
fn navigation_fits_and_changes_the_active_panel() {
    for width in [400.0, 800.0] {
        let mut rt = runtime(0, width);
        let [x, _, w, _] = rt.presented("sections").unwrap().0;
        assert!(x >= 0.0 && x + w <= width + 0.1);
        assert!(
            SegmentedControl::new(&PAGES, Some(0))
                .width(Some(w))
                .labels_fit(&Kit::neutral(true))
        );
        tap(&mut rt, "segment2");
        assert!(rt.find("compare").is_some());
    }
}

#[test]
fn table_keyboard_moves_selection() {
    let mut rt = runtime(1, 800.0);
    rt.update(|_, tx| tx.focus("imports", true));
    settle(&mut rt);
    key(&mut rt, Key::Down);
    assert_eq!(rt.state.activity.imports.state.selected_len(), 1);
    key(&mut rt, Key::End);
    assert!(rt.state.activity.imports.state.is_selected("FN-0001"));
    let [_, y, _, h] = rt.presented("FN-0001").unwrap().0;
    let [_, top, _, height] = rt.presented("imports").unwrap().0;
    assert!(y > top && y + h <= top + height + 0.1);
    tap(&mut rt, "header/id");
    assert_eq!(
        rt.state.activity.imports.rows().next().unwrap().id(),
        "FN-0001"
    );
    let [_, y, _, _] = rt.presented("FN-0001").unwrap().0;
    assert!(y < top + height / 2.0);
}

#[test]
fn table_filters_sort_and_selection_work_together() {
    for width in [400.0, 800.0] {
        let mut rt = runtime(1, width);
        tap(&mut rt, "FN-1000");
        assert!(rt.state.activity.imports.state.is_selected("FN-1000"));
        tap(&mut rt, "import-search");
        type_text(&mut rt, "CAMERA");
        assert_eq!(rt.state.activity.imports.rows().len(), 250);
        tap(&mut rt, "status-filter/segment2");
        assert_eq!(rt.state.activity.imports.rows().len(), 57);
        assert!(rt.find("FN-1000").is_none());
        assert!(rt.state.activity.imports.state.is_selected("FN-1000"));
        tap(&mut rt, "header/files");
        let imports = &rt.state.activity.imports;
        assert_eq!(imports.state.sort(), Some(("files", SortDir::Ascending)));
        assert!(
            imports
                .rows()
                .is_sorted_by(|a, b| a.compare(b, "files").is_le())
        );
        tap(&mut rt, "header/files");
        let imports = &rt.state.activity.imports;
        assert_eq!(imports.state.sort(), Some(("files", SortDir::Descending)));
        assert_eq!(imports.rows().next().unwrap().id(), "FN-0656");
        assert!(rt.find("FN-0656").is_some());
        rt.focus_by_role("button", "Clear search");
        key(&mut rt, Key::Text(" ".into()));
        assert_eq!(rt.state.activity.imports.rows().len(), 231);
        type_text(&mut rt, "glacier");
        assert!(rt.find("no-imports").is_some() && rt.find("imports").is_none());
        tap(&mut rt, "clear-filters");
        let imports = &rt.state.activity.imports;
        assert_eq!(imports.rows().len(), 1000);
        assert!(
            imports
                .rows()
                .is_sorted_by(|a, b| a.compare(b, "files").is_ge())
        );
        assert!(imports.state.is_selected("FN-1000"));
        // A user can type again immediately after either clear action.
        type_text(&mut rt, "CAMERA");
        assert_eq!(rt.state.activity.imports.rows().len(), 250);
        tap(&mut rt, "clear-selection");
        assert_eq!(rt.state.activity.imports.state.selected_len(), 0);
        assert!(rt.find("clear-selection").is_none());
    }
}

#[test]
fn table_resize_keeps_header_and_cells_aligned() {
    let mut rt = runtime(1, 800.0);
    let before = rt.presented("header/source").unwrap().0;
    let (x, y) = rt.find("header/source/resize").unwrap();
    rt.pointer_down(x, y);
    rt.frame(0.0);
    for step in 1..=4 {
        rt.pointer_move(x + step as f32 * 8.0, y);
        rt.frame(0.0);
    }
    rt.pointer_up(x + 32.0, y);
    settle(&mut rt);
    let after = rt.presented("header/source").unwrap().0;
    assert!(after[2] > before[2]);
    let cell = rt.presented("FN-1000/source").unwrap().0;
    assert_eq!((after[0], after[2]), (cell[0], cell[2]));
    assert_eq!(
        rt.state.activity.imports.state.sort(),
        Some(("id", SortDir::Descending))
    );
}

#[test]
fn table_shift_selects_a_range_and_retains_ids_after_sort() {
    let mut rt = runtime(1, 800.0);
    tap(&mut rt, "FN-0999");
    let mut down = KeyEvent::from(Key::Down);
    down.mods.shift = true;
    rt.key(down);
    settle(&mut rt);
    tap(&mut rt, "header/source");
    let table = &rt.state.activity.imports.state;
    assert_eq!(table.selected_len(), 2);
    assert!(table.is_selected("FN-0999") && table.is_selected("FN-0998"));
}

#[test]
fn table_controls_fit_on_both_sides_of_the_breakpoint() {
    for width in [400.0, 619.0, 620.0, 800.0] {
        let rt = runtime(1, width);
        let rect = |key: &str| {
            rt.presented(key)
                .unwrap_or_else(|| panic!("missing {key}"))
                .0
        };
        let [x, y, w, h] = rect("import-search");
        let [fx, fy, fw, fh] = rect("status-filter");
        let [gx, gy, gw, gh] = rect("imports");
        assert!(x >= 0.0 && x + w <= width && fx >= 0.0 && fx + fw <= width);
        assert!(x + w <= fx || y + h <= fy);
        assert!(y + h <= gy && fy + fh <= gy && gy + gh <= 554.1);
        let mut kit = Kit::neutral(true);
        kit.segments_fit_labels = true;
        assert!(
            SegmentedControl::new(&activity::FILTERS, Some(0))
                .width(Some(fw))
                .labels_fit(&kit)
        );
        assert_eq!(rt.find("header/trail").is_some(), width >= 620.0);
        let [last, _, cell_w, _] = rect("header/files");
        assert!(
            gx >= 0.0 && gx + gw <= width && last + cell_w <= gx + gw + 0.1,
            "last column at {width}"
        );
    }
}

#[test]
fn input_can_toggle_comparison() {
    let mut rt = runtime(2, 400.0);
    tap(&mut rt, "compare");
    assert!(rt.state.trend.hide_previous);
}

#[test]
fn preferences_keyboard_patterns() {
    for w in [400., 800.] {
        let mut rt = runtime(3, w);
        support::check_switch(
            &mut rt,
            "autosave",
            "Save imported notes automatically",
            |s| s.prefs.autosave,
        );
        for dismiss in ["Escape", "Cancel", "Reset"] {
            support::activate(&mut rt, "request-reset", "button", "Reset preferences");
            assert!(rt.state.prefs.confirm);
            for _ in 0..4 {
                let focused = rt
                    .elements()
                    .into_iter()
                    .find(|e| e.focused)
                    .expect("dialog focus");
                assert!(
                    focused.path.contains("restore"),
                    "focus left dialog: {}",
                    focused.path
                );
                key(&mut rt, Key::Tab);
            }
            match dismiss {
                "Escape" => key(&mut rt, Key::Escape),
                "Cancel" => support::activate(&mut rt, "cancel", "button", "Cancel"),
                _ => support::activate(&mut rt, "reset", "button", "Reset"),
            }
            assert!(!rt.state.prefs.confirm);
            support::assert_focus(&rt, "request-reset");
        }
    }
}

#[test]
fn cancel_preserves_settings_and_confirm_resets() {
    let mut rt = runtime(3, 400.0);
    tap(&mut rt, "autosave");
    tap(&mut rt, "request-reset");
    assert!(rt.state.prefs.confirm);
    key(&mut rt, Key::Escape);
    assert!(rt.state.prefs.autosave && !rt.state.prefs.confirm);
    tap(&mut rt, "request-reset");
    tap(&mut rt, "reset");
    assert!(!rt.state.prefs.autosave && !rt.state.prefs.confirm);
}

#[test]
fn picker_search_and_commit() {
    let mut rt = runtime(3, 800.0);
    tap(&mut rt, "trail-value-trigger");
    assert!(rt.state.prefs.picker.is_open());
    type_text(&mut rt, "ced");
    key(&mut rt, Key::Enter);
    assert_eq!(rt.state.prefs.location.as_deref(), Some("Cedar grove"));
    assert!(!rt.state.prefs.picker.is_open());
}
