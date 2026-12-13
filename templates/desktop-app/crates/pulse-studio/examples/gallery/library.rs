//! Editable search, stable filtered rows, a narrow layout and an empty state.
use super::{State, caption, title};
use rune::{El, ScrollSpec, TextEdit, col, row, spacer};
use rune_kit_core::{Button, ButtonVariant, Kit, TextInput};

#[derive(Default)]
pub struct Library {
    pub search: TextEdit,
    pub saved: std::collections::BTreeSet<usize>,
}

pub(super) const ROUTES: [&str; 8] = [
    "Alpine meadow",
    "Cedar grove",
    "North ridge",
    "Lighthouse trail",
    "Salt marsh",
    "River bend",
    "Granite pass",
    "Pine hollow",
];

fn entry(id: usize, saved: bool, k: &Kit, compact: bool) -> El {
    let name = format!(
        "{} · {:02}",
        ROUTES[id % ROUTES.len()],
        id / ROUTES.len() + 1
    );
    let action = Button::new(if saved { "Saved" } else { "Save" })
        .variant(if saved {
            ButtonVariant::Contrast
        } else {
            ButtonVariant::Outline
        })
        .on_press(move |s: &mut State| {
            if !s.library.saved.remove(&id) {
                s.library.saved.insert(id);
            }
        })
        .build(k)
        .key(format!("save-{id}"));
    let mut item = row()
        .key(format!("note-{id}"))
        .w_full()
        .h(51.0)
        .px(12.0)
        .center_y()
        .gap(12.0)
        .child(caption(name, k.c.text_strong).truncate().shrink())
        .child(spacer());
    if !compact {
        item = item.child(caption(format!("{} photos", id % 13 + 2), k.c.text_weak).w(88.0));
    }
    item.child(action)
}

pub fn view(s: &State, k: &Kit, compact: bool) -> El {
    let model = &s.library;
    let search = TextInput::new(&model.search)
        .label("Filter notes")
        .placeholder("Search by trail name")
        .width(None)
        .large()
        .on_edit(|s: &mut State| &mut s.library.search)
        .build(k)
        .key("search");
    let query = model.search.text.trim().to_lowercase();
    let mut list = col()
        .key("results")
        .min_h(0.0)
        .grow(1.0)
        .scroll(ScrollSpec::default())
        .fill(k.c.bg_deep)
        .radius(12.0);
    let mut count = 0;
    for id in 0..64 {
        if ROUTES[id % ROUTES.len()].to_lowercase().contains(&query) {
            list = list.child(entry(id, model.saved.contains(&id), k, compact));
            count += 1;
        }
    }
    if count == 0 {
        list = list
            .center()
            .gap(14.0)
            .child(caption("No matching trails", k.c.text_strong).key("no-results"))
            .child(
                Button::new("Clear search")
                    .on_press(|s: &mut State| s.library.search = TextEdit::default())
                    .build(k)
                    .key("clear"),
            );
    }
    col()
        .gap(14.0)
        .child(
            row()
                .center_y()
                .justify_between()
                .child(title("Trail notes", k))
                .child(caption(
                    format!("{count} found   /   {} saved", model.saved.len()),
                    k.c.text_weak,
                )),
        )
        .child(search)
        .child(list)
}
