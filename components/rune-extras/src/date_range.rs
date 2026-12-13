use super::{Bind, CivilDate, DateRange, DateRangeError, DateRangePreset};
use crate::kit::{
    Button, ButtonVariant, DatePicker, DatePickerState, DateRange as CalendarRange, DateValue, Kit,
    Placement, Popover, headless::TextField,
};
use rune::{El, HasPopup, Key, TextEdit, Tx, col, row, spacer, text, text_input};

/// A date-only range editor. Use a unique key per mounted instance and pass the host's civil
/// today at construction. Consumers can read the committed range from their app state.
pub struct DateRangePicker {
    key: String,
    label: String,
    today: CivilDate,
    committed: Option<DateRange>,
    start: TextEdit,
    end: TextEdit,
    calendar: DatePickerState,
    open: bool,
    validate: bool,
}

impl DateRangePicker {
    pub fn new(
        key: impl Into<String>,
        label: impl Into<String>,
        today: CivilDate,
        committed: Option<DateRange>,
    ) -> Self {
        let mut picker = Self {
            key: key.into(),
            label: label.into(),
            today,
            committed,
            start: TextEdit::default(),
            end: TextEdit::default(),
            calendar: DatePickerState::with_range_focus(None, native(today)),
            open: false,
            validate: false,
        };
        picker.set_draft(committed);
        picker
    }

    pub fn committed(&self) -> Option<DateRange> {
        self.committed
    }

    /// Replace the host value and any open draft after an external change.
    pub fn set_committed(&mut self, range: Option<DateRange>) {
        self.committed = range;
        self.set_draft(range);
    }

    /// Open a fresh draft. Hosts opening programmatically can focus `calendar_focus_key()`.
    pub fn open(&mut self) {
        self.set_draft(self.committed);
        self.open = true;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn calendar_focus_key(&self) -> String {
        self.key(&format!("calendar-day-{}", self.calendar.focused()))
    }

    fn draft(&self) -> Result<Option<DateRange>, DateRangeError> {
        DateRange::from_fields(&self.start.text, &self.end.text)
    }

    fn sync_calendar(&mut self) {
        let selected = self.draft().ok().flatten();
        self.calendar.set_selected_range(
            selected.map(|range| CalendarRange::new(native(range.start()), native(range.end()))),
        );
        if selected.is_none() {
            let start = self.start.text.trim().parse().ok();
            let end = self.end.text.trim().parse().ok();
            self.calendar
                .focus_date(native(start.or(end).unwrap_or(self.today)));
        }
    }

    fn set_draft(&mut self, range: Option<DateRange>) {
        self.start = TextEdit::new(range.map_or_else(String::new, |r| r.start().to_string()));
        self.end = TextEdit::new(range.map_or_else(String::new, |r| r.end().to_string()));
        self.sync_calendar();
        self.validate = false;
    }

    fn close(&mut self, tx: &mut Tx) {
        self.open = false;
        tx.focus(self.key("button"), true);
    }

    fn key(&self, suffix: &str) -> String {
        format!("{}-{suffix}", self.key)
    }

    /// Build the range trigger and mount the open popover in the host's overlay layer.
    pub fn view<S: 'static>(
        state: &S,
        kit: &Kit,
        bind: Bind<S, Self>,
        viewport_width: f32,
        layer: &mut Vec<El>,
    ) -> El {
        Self::view_with_apply(state, kit, bind, viewport_width, layer, |_, _, _| {})
    }

    /// Notify the host after a successful Apply, including when Apply clears the range.
    pub fn view_with_apply<S: 'static>(
        state: &S,
        kit: &Kit,
        bind: Bind<S, Self>,
        viewport_width: f32,
        layer: &mut Vec<El>,
        on_apply: impl Fn(&mut S, Option<DateRange>, &mut Tx) + 'static,
    ) -> El {
        let picker = (bind.get)(state);
        let summary = picker.committed.map_or_else(
            || "All dates".to_owned(),
            |r| format!("{} – {}", r.start(), r.end()),
        );
        let name = format!("{}: {summary}", picker.label);
        let trigger = Button::new(summary)
            .press_on_return(true)
            .variant(ButtonVariant::Outline)
            .on_press(move |state: &mut S, tx: &mut Tx| {
                let picker = (bind.edit)(state);
                picker.open();
                tx.focus(picker.calendar_focus_key(), true);
            })
            .build(kit)
            .key(picker.key("button"))
            .label(name)
            .has_popup(HasPopup::Dialog)
            .expanded(picker.open);

        let mut popup = Popover::new(&picker.key)
            .trigger(trigger)
            .placement(Placement::BottomStart)
            .open(picker.open)
            .label(&picker.label)
            .on_close_tx(move |state: &mut S, tx| (bind.edit)(state).close(tx));
        if picker.open {
            let width = (viewport_width - 24.).clamp(240., 366.);
            popup = popup
                .width(width)
                .child(picker.body(kit, bind, width, on_apply));
        }

        let mut popup_kit = kit.clone();
        popup_kit.popover_escape = true;
        popup.build(&popup_kit, layer)
    }

    fn input<S: 'static>(
        &self,
        kit: &Kit,
        bind: Bind<S, Self>,
        start: bool,
        error: Option<DateRangeError>,
    ) -> El {
        let (label, key, edit, invalid) = if start {
            (
                "Start date",
                self.key("start"),
                &self.start,
                matches!(
                    error,
                    Some(DateRangeError::InvalidStart | DateRangeError::MissingStart)
                ),
            )
        } else {
            (
                "End date",
                self.key("end"),
                &self.end,
                matches!(
                    error,
                    Some(
                        DateRangeError::InvalidEnd
                            | DateRangeError::MissingEnd
                            | DateRangeError::Reversed
                    )
                ),
            )
        };

        let border = if invalid {
            kit.c.danger.fg
        } else {
            kit.c.border_weak
        };
        let editor = text_input(edit, kit.ty.ui_compact)
            .h(32.)
            .w_full()
            .px(8.)
            .py(6.)
            .radius(kit.radius.sm)
            .color(kit.c.text_base)
            .fill(kit.c.bg_base)
            .border(1., border)
            .focus_ring(2., -2., kit.c.border_focus)
            .caret(kit.c.text_base, kit.selection());
        let mut input = TextField::wrap(editor)
            .key(key)
            .single_line()
            .label(label)
            .placeholder("YYYY-MM-DD", kit.c.text_weak)
            .invalid(invalid)
            .on_edit(move |s: &mut S| {
                let picker = (bind.edit)(s);
                if start {
                    &mut picker.start
                } else {
                    &mut picker.end
                }
            })
            .on_change(move |s: &mut S, _| (bind.edit)(s).sync_calendar());
        if invalid {
            input = input.description(error.unwrap().to_string());
        }
        col()
            .gap(4.)
            .grow(1.)
            .min_w(0.)
            .child(text(label).font(kit.ty.text_small).color(kit.c.text_base))
            .child(input.build().key_context("Typing"))
    }

    fn body<S: 'static>(
        &self,
        kit: &Kit,
        bind: Bind<S, Self>,
        width: f32,
        on_apply: impl Fn(&mut S, Option<DateRange>, &mut Tx) + 'static,
    ) -> El {
        let draft = self.draft();
        let error = self.validate.then(|| draft.err()).flatten();
        let inputs = if width < 300. { col() } else { row() }
            .gap(10.)
            .child(self.input(kit, bind, true, error))
            .child(self.input(kit, bind, false, error));
        let presets = row()
            .gap(6.)
            .child(self.preset(
                kit,
                bind,
                DateRangePreset::Last7Days,
                "Last 7 days",
                "last-7-days",
            ))
            .child(self.preset(
                kit,
                bind,
                DateRangePreset::ThisMonth,
                "This month",
                "this-month",
            ));
        let calendar = DatePicker::new(&self.calendar)
            .key(self.key("calendar"))
            .today(native(self.today))
            .on_edit(move |s: &mut S| &mut (bind.edit)(s).calendar)
            .on_range_anchor(move |s: &mut S, day| {
                let picker = (bind.edit)(s);
                picker.start = TextEdit::new(day.to_string());
                picker.end = TextEdit::default();
                picker.validate = false;
            })
            .on_select_range(move |s: &mut S, range| {
                let picker = (bind.edit)(s);
                picker.start = TextEdit::new(range.start.to_string());
                picker.end = TextEdit::new(range.end.to_string());
                picker.validate = false;
            })
            .build(kit);

        let actions = row()
            .gap(6.)
            .child(
                Button::new("Clear")
                    .press_on_return(true)
                    .variant(ButtonVariant::Ghost)
                    .on_press(move |s: &mut S, _: &mut Tx| (bind.edit)(s).set_draft(None))
                    .build(kit)
                    .key(self.key("clear")),
            )
            .child(spacer())
            .child(
                Button::new("Cancel")
                    .press_on_return(true)
                    .variant(ButtonVariant::Ghost)
                    .on_press(move |s: &mut S, tx: &mut Tx| (bind.edit)(s).close(tx))
                    .build(kit)
                    .key(self.key("cancel")),
            )
            .child(
                Button::new("Apply")
                    .press_on_return(true)
                    .variant(ButtonVariant::Submit)
                    .on_press(move |s: &mut S, tx: &mut Tx| {
                        let picker = (bind.edit)(s);
                        match picker.draft() {
                            Ok(range) => {
                                picker.committed = range;
                                picker.close(tx);
                                on_apply(s, range, tx);
                            }
                            Err(error) => {
                                picker.validate = true;
                                let suffix = match error {
                                    DateRangeError::MissingStart | DateRangeError::InvalidStart => {
                                        "start"
                                    }
                                    _ => "end",
                                };
                                tx.focus(picker.key(suffix), true);
                            }
                        }
                    })
                    .build(kit)
                    .key(self.key("apply")),
            );

        // Keep the action row stationary while an invalid date is corrected.
        let feedback = match error {
            Some(error) => text(error.to_string())
                .key(self.key("error"))
                .role("alert")
                .color(kit.c.danger.fg),
            None if let Ok(Some(range)) = draft => text(format!(
                "Selected {} through {}.",
                range.start(),
                range.end()
            ))
            .key(self.key("selection"))
            .role("status")
            .color(kit.c.text_weak),
            None => text(if self.calendar.range_anchor().is_some() {
                "Choose an end date."
            } else {
                "Both dates are included."
            })
            .color(kit.c.text_weak),
        };
        col()
            .gap(9.)
            .on_key_preview(move |s: &mut S, event, tx| {
                if event.key == Key::Escape {
                    (bind.edit)(s).close(tx);
                    return true;
                }
                false
            })
            .child(
                text(&self.label)
                    .font(kit.ty.body_medium)
                    .color(kit.c.text_strong),
            )
            .child(inputs)
            .child(
                row()
                    .h(34.)
                    .center_y()
                    .child(feedback.font(kit.ty.text_small).wrap().w_full()),
            )
            .child(presets)
            .child(row().center().child(calendar))
            .child(actions)
    }

    fn preset<S: 'static>(
        &self,
        kit: &Kit,
        bind: Bind<S, Self>,
        preset: DateRangePreset,
        label: &str,
        key: &str,
    ) -> El {
        Button::new(label)
            .press_on_return(true)
            .variant(ButtonVariant::Outline)
            .on_press(move |s: &mut S, _: &mut Tx| {
                let picker = (bind.edit)(s);
                picker.set_draft(Some(preset.range(picker.today)));
            })
            .build(kit)
            .key(self.key(key))
    }
}

fn native(date: CivilDate) -> DateValue {
    let (year, month, day) = date.parts();
    DateValue::new(year, month, day).expect("CivilDate and DateValue share the same bounds")
}
