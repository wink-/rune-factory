use super::model::{Input, Model, Row};
use rune::{AppHandle, AppSpec, Cx, El, Runtime};
use rune_extras::{
    Bind, ColumnPreferences, Grid, GridSearchOptions,
    design::{Accent, Appearance, Density, Design},
    kit::root,
    shortcuts::{Actions, GRID, Shortcuts},
};
use serde::Deserialize;
use serde_json::json;
use std::cell::{Cell, RefCell};
use wasm_bindgen::prelude::*;

struct State {
    model: Model,
    keys: Shortcuts,
    revision: u32,
    /// Set when a replacement can track fewer column preferences than the cached ones.
    replaced: Cell<bool>,
}

thread_local! {
    static APP: RefCell<Option<AppHandle<State>>> = const { RefCell::new(None) };
}

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace=window, js_name=runeGridNotify)]
    fn notify(event: &str, payload: &str);
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let d = Design::new(
        Appearance {
            dark: s.model.dark,
            density: Density::Compact,
        },
        Accent::Ocean,
        cx.window_size(),
    );
    let b: Bind<State, Grid<Row>> = Bind::new(|s| &s.model.grid, |s| &mut s.model.grid);
    let mut actions = Actions::new(Bind::new(|s: &State| &s.keys, |s| &mut s.keys));
    Grid::actions(s, &mut actions, b);
    let grid = Grid::with_density(s, &d.kit, b, &s.model.label, d.narrow, d.density);
    actions.wrap(
        s,
        &d.kit,
        root(
            rune::col().padding(10.).fill(d.kit.c.bg_base).child(grid),
            vec![],
        ),
    )
}

#[derive(Default)]
struct Published {
    revision: u32,
    count: usize,
    first: Option<String>,
    last: Option<String>,
    query: String,
    sort: Option<(String, bool)>,
    selected: Vec<String>,
    columns: ColumnPreferences,
    search: GridSearchOptions,
}

fn publish(rt: &Runtime<State>, previous: &mut Option<Published>) {
    let m = &rt.state.model;
    for change in m.take_edits() {
        notify("cell-change", &change.to_string());
    }
    if rt.pressing() {
        return;
    }
    // `columns_changed` only compares the fields the current policy tracks, so a replacement
    // that stops remembering some of them would keep publishing the earlier values.
    if rt.state.replaced.replace(false) {
        *previous = None;
    }
    let g = &m.grid;
    let data = g.data();
    let count = data.len();
    let first = (!data.is_empty()).then(|| data.id(0));
    let last = (!data.is_empty()).then(|| data.id(count - 1));
    let query = g.query();
    let sort = g.sort_state();
    let search = g.search_options();
    let selected_same = previous
        .as_ref()
        .is_some_and(|p| g.selection().eq(p.selected.iter().map(String::as_str)));
    let columns_same = previous
        .as_ref()
        .is_some_and(|p| !g.columns_changed(&p.columns));
    let unchanged = previous.as_ref().is_some_and(|p| {
        p.revision == rt.state.revision
            && p.count == count
            && p.first.as_deref() == first
            && p.last.as_deref() == last
            && p.query == query
            && p.sort.as_ref().map(|(id, desc)| (id.as_str(), *desc)) == sort
            && p.search == search
            && selected_same
            && columns_same
    });
    if unchanged {
        return;
    }
    let p = previous.get_or_insert_with(Published::default);
    if p.first.as_deref() != first {
        p.first = first.map(str::to_owned);
    }
    if p.last.as_deref() != last {
        p.last = last.map(str::to_owned);
    }
    if p.query != query {
        p.query = query.to_owned();
    }
    if p.sort.as_ref().map(|(id, desc)| (id.as_str(), *desc)) != sort {
        p.sort = sort.map(|(id, desc)| (id.to_owned(), desc));
    }
    if p.search != search {
        p.search = search;
    }
    if !selected_same {
        p.selected = g.selection().map(str::to_owned).collect();
    }
    if !columns_same {
        p.columns = g.column_preferences();
    }
    p.revision = rt.state.revision;
    p.count = count;
    let state = json!({
        "revision": p.revision, "count": p.count,
        "firstId": p.first, "lastId": p.last,
        "query": p.query, "sort": p.sort, "selected": p.selected,
        "columns": p.columns, "search": p.search
    })
    .to_string();
    notify("state-change", &state);
}

fn parse(raw: &str) -> Result<Input, JsValue> {
    serde_json::from_str(raw).map_err(|e| JsValue::from_str(&e.to_string()))
}

#[wasm_bindgen]
pub fn start(raw: &str) -> Result<(), JsValue> {
    let model = Model::new(parse(raw)?)?;
    let state = State {
        model,
        keys: Shortcuts::new(&[GRID], &[])?,
        revision: 1,
        replaced: Cell::new(false),
    };
    let mut last: Option<Published> = None;
    let app = AppSpec::new(
        "Rune Grid",
        (960., 480.),
        || unreachable!("state supplied by host"),
        view,
    )
    .with_state(state)
    .on_frame_drawn(move |rt| publish(rt, &mut last));
    APP.with_borrow_mut(|slot| *slot = Some(app.handle()));
    app.try_run().map_err(|e| JsValue::from_str(&e.to_string()))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Command {
    Search(String),
    Sort(String, bool),
    ResetColumns,
    Replace(Input),
}

#[wasm_bindgen]
pub fn command(raw: &str) -> Result<(), JsValue> {
    let cmd: Command = serde_json::from_str(raw).map_err(|e| JsValue::from_str(&e.to_string()))?;
    let result: Result<(), JsValue> = APP.with_borrow(|slot| {
        let app = slot
            .as_ref()
            .ok_or_else(|| JsValue::from_str("Rune Grid is not mounted"))?;
        app.update(move |s, tx| {
            let scroll_to_top = matches!(&cmd, Command::Search(_) | Command::Replace(_));
            tx.instant();
            let g = &mut s.model.grid;
            match cmd {
                Command::Search(q) => g.search(&q),
                Command::Sort(field, desc) => {
                    if let Err(e) = g.sort(&field, desc) {
                        notify("grid-error", &json!(e).to_string());
                        return;
                    }
                }
                Command::ResetColumns => g.reset_columns(),
                Command::Replace(input) => {
                    // Flush edits committed against the outgoing model before replacing it.
                    for change in s.model.take_edits() {
                        notify("cell-change", &change.to_string());
                    }
                    match Model::new(input) {
                        Ok(new) => {
                            s.model = new;
                            s.replaced.set(true);
                        }
                        Err(e) => {
                            notify("grid-error", &json!(e).to_string());
                            return;
                        }
                    }
                }
            }
            s.revision = s.revision.wrapping_add(1);
            if scroll_to_top {
                tx.scroll_to_y("grid/viewport-scroll-area/viewport", 0.);
            }
        });
        Ok(())
    });
    result
}

#[wasm_bindgen]
pub fn dispose() {
    APP.with_borrow_mut(|slot| {
        if let Some(app) = slot.take() {
            app.quit();
        }
    });
}
