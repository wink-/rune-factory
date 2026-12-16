use super::{Ui, fill, key, runtime, settle, sized, tap};
use crate::State;
use rune::{Key, KeyEvent, runtime::ElementInfo};
use rune_extras::DateRange;
use rune_showcase_demo::trade_log::visible;

fn node(ui: &Ui, key: &str) -> ElementInfo {
    ui.elements()
        .into_iter()
        .find(|node| !node.exiting && node.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("Missing {key}"))
}

fn press(ui: &mut Ui, k: Key) {
    ui.key(KeyEvent::from(k.clone()));
    ui.key_up(KeyEvent::from(k));
    settle(ui);
}

fn committed(ui: &Ui) -> Option<DateRange> {
    ui.state.trade_dates.committed()
}

fn type_date(ui: &mut Ui, field: &str, date: &str) {
    tap(ui, field);
    for digit in date.chars() {
        key(ui, Key::Text(digit.to_string()));
    }
}

#[test]
fn typed_cross_year_range_validation_and_recovery() {
    let mut ui = runtime(16);
    tap(&mut ui, "trade-dates-button");
    type_date(&mut ui, "trade-dates-start", "2023-12-29");
    type_date(&mut ui, "trade-dates-end", "2024-02-30");
    tap(&mut ui, "trade-dates-apply");
    assert_eq!(committed(&ui), None);
    assert_eq!(visible(committed(&ui)).count(), 6);
    let error = node(&ui, "trade-dates-error");
    assert_eq!(error.role, "alert");
    assert_eq!(
        error.text.as_deref(),
        Some("Enter a real end date as YYYY-MM-DD.")
    );
    assert!(
        ui.elements()
            .iter()
            .any(|el| el.focused && el.accessible_name.as_deref() == Some("End date"))
    );

    fill(&mut ui, "trade-dates-end", "2023-12-28");
    tap(&mut ui, "trade-dates-apply");
    assert_eq!(
        node(&ui, "trade-dates-error").text.as_deref(),
        Some("End date must be on or after start date.")
    );
    assert_eq!(committed(&ui), None);

    fill(&mut ui, "trade-dates-end", "2024-02-29");
    assert!(ui.find("trade-dates-error").is_none());
    tap(&mut ui, "trade-dates-apply");
    assert_eq!(
        committed(&ui),
        DateRange::from_fields("2023-12-29", "2024-02-29").unwrap()
    );
    assert_eq!(visible(committed(&ui)).count(), 5);
    assert_eq!(ui.presented_focus_key(), Some("trade-dates-button"));
}

#[test]
fn presets_clear_and_cancel_keep_committed_filter_until_apply() {
    let mut ui = runtime(16);
    tap(&mut ui, "trade-dates-button");
    tap(&mut ui, "trade-dates-last-7-days");
    assert_eq!(committed(&ui), None);
    assert!(node(&ui, "trade-dates-calendar-day-2024-02-23").item_selected);
    assert!(node(&ui, "trade-dates-calendar-day-2024-02-29").item_selected);
    tap(&mut ui, "trade-dates-apply");
    assert_eq!(
        committed(&ui),
        DateRange::from_fields("2024-02-23", "2024-02-29").unwrap()
    );
    assert_eq!(visible(committed(&ui)).count(), 2);

    tap(&mut ui, "trade-dates-button");
    tap(&mut ui, "trade-dates-this-month");
    assert!(node(&ui, "trade-dates-calendar-day-2024-02-01").item_selected);
    tap(&mut ui, "trade-dates-cancel");
    assert_eq!(visible(committed(&ui)).count(), 2);

    tap(&mut ui, "trade-dates-button");
    tap(&mut ui, "trade-dates-clear");
    assert_eq!(visible(committed(&ui)).count(), 2);
    tap(&mut ui, "trade-dates-apply");
    assert_eq!(visible(committed(&ui)).count(), 6);
    assert_eq!(committed(&ui), None);
}

#[test]
fn calendar_navigation_focus_selection_and_bounds_in_both_themes() {
    for (width, dark) in [(360., false), (1040., true)] {
        let mut ui = sized(
            State {
                page: 16,
                dark,
                ..State::default()
            },
            width,
            1.,
        );
        let trigger = node(&ui, "trade-dates-button");
        assert_eq!(
            trigger.accessible_name.as_deref(),
            Some("Trade dates: All dates")
        );
        assert_eq!(trigger.expanded, Some(false));
        tap(&mut ui, "trade-dates-button");
        assert_eq!(node(&ui, "trade-dates-button").expanded, Some(true));
        let editors = ui.elements();
        for label in ["Start date", "End date"] {
            assert!(
                editors
                    .iter()
                    .any(|el| el.role == "textbox" && el.accessible_name.as_deref() == Some(label)),
                "Missing named textbox {label}"
            );
        }
        let grid = node(&ui, "trade-dates-calendar-grid");
        assert_eq!(grid.role, "grid");
        assert!(grid.accessible_name.unwrap().contains("February 2024"));
        let leap = "trade-dates-calendar-day-2024-02-29";
        assert_eq!(ui.presented_focus_key(), Some(leap));
        let day = node(&ui, leap);
        assert_eq!(day.role, "gridcell");
        assert!(day.accessible_name.unwrap().contains("February"));

        for element in [
            "trade-dates-content",
            "trade-dates-start",
            "trade-dates-end",
            "trade-dates-calendar-grid",
            "trade-dates-apply",
        ] {
            let ([x, y, w, h], _) = ui
                .presented(element)
                .unwrap_or_else(|| panic!("Missing {element}"));
            assert!(
                x >= -0.5
                    && x + w <= width + 0.5
                    && y >= -0.5
                    && y + h <= 690.5
                    && w > 0.
                    && h > 0.,
                "{element}: [{x}, {y}, {w}, {h}] at {width}"
            );
        }

        key(&mut ui, Key::Left);
        assert_eq!(
            ui.presented_focus_key(),
            Some("trade-dates-calendar-day-2024-02-28")
        );
        press(&mut ui, Key::Enter);
        press(&mut ui, Key::Escape);
        assert!(!ui.state.trade_dates.is_open());
        assert_eq!(ui.presented_focus_key(), Some("trade-dates-button"));

        press(&mut ui, Key::Enter);
        assert_eq!(ui.presented_focus_key(), Some(leap));
        press(&mut ui, Key::Enter);
        key(&mut ui, Key::Right);
        assert_eq!(
            ui.presented_focus_key(),
            Some("trade-dates-calendar-day-2024-03-01")
        );
        press(&mut ui, Key::Enter);
        assert!(node(&ui, "trade-dates-calendar-day-2024-03-01").item_selected);
        assert_eq!(committed(&ui), None);
        tap(&mut ui, "trade-dates-apply");
        assert_eq!(
            committed(&ui),
            DateRange::from_fields("2024-02-29", "2024-03-01").unwrap()
        );
    }
}
