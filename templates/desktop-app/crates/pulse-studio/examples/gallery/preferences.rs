//! A searchable picker and a confirmation dialog sharing a single overlay host.
use super::{State, caption, title};
use rune::{El, col, row};
use rune_kit_core::{
    Button, ButtonVariant, Combobox, ComboboxEvent, ComboboxOption, ComboboxState, Dialog, Kit,
    Switch,
};

#[derive(Default)]
pub struct Preferences {
    pub picker: ComboboxState,
    pub location: Option<String>,
    pub confirm: bool,
    pub autosave: bool,
}

impl Preferences {
    pub fn open_picker(&mut self) {
        self.picker.step(ComboboxEvent::Toggle {
            current: self.location.as_deref(),
        });
    }
}

pub fn view(s: &State, k: &Kit, layers: &mut Vec<El>, compact: bool) -> El {
    let p = &s.prefs;
    let options = [
        "Alpine meadow",
        "Cedar grove",
        "North ridge",
        "River bend",
        "West lake",
    ]
    .map(|name| ComboboxOption::new(name, name));
    let location = Combobox::new("trail", &p.picker, &options, |s: &mut State| {
        &mut s.prefs.picker
    })
    .label("Home trail")
    .current(p.location.as_deref())
    .placeholder("Choose a trail")
    .search_placeholder("Find a trail")
    .empty_message("No matching trails")
    .width(if compact { 220.0 } else { 310.0 })
    .on_choose(|s, id, _| s.prefs.location = Some(id.into()))
    .build(k, layers);

    let actions = row()
        .justify_end()
        .padding(16.0)
        .gap(10.0)
        .child(
            Button::new("Cancel")
                .on_press(|s: &mut State| s.prefs.confirm = false)
                .build(k)
                .key("cancel"),
        )
        .child(
            Button::new("Reset")
                .variant(ButtonVariant::Contrast)
                .on_press(|s: &mut State| s.prefs = Preferences::default())
                .build(k)
                .key("reset"),
        );
    Dialog::new("restore", "Reset preferences?")
        .width(if compact { 320.0 } else { 400.0 })
        .fit()
        .description("Your trail notes and saved items will stay in place.")
        .open(p.confirm)
        .on_close(|s: &mut State| s.prefs.confirm = false)
        .child(actions)
        .build(k, layers);

    col()
        .gap(18.0)
        .child(title("Preferences", k))
        .child(
            col()
                .gap(10.0)
                .child(caption("Home trail", k.c.text_strong))
                .child(location),
        )
        .child(
            Switch::new(p.autosave)
                .label("Save imported notes automatically")
                .on_toggle(|s: &mut State| s.prefs.autosave = !s.prefs.autosave)
                .build(k)
                .key("autosave"),
        )
        .child(
            row().child(
                Button::new("Reset preferences")
                    .variant(ButtonVariant::Outline)
                    .on_press(|s: &mut State| s.prefs.confirm = true)
                    .build(k)
                    .key("request-reset"),
            ),
        )
}
