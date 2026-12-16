use super::model::{Input, Model, Row};
use rune::{AppHandle, AppSpec, Cx, El, Runtime};
use rune_extras::{
    Bind, Grid,
    design::{Accent, Appearance, Density, Design},
    kit::root,
    shortcuts::{Actions, GRID, Shortcuts},
};
use serde::Deserialize;
use serde_json::json;
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

struct State {
    model: Model,
    keys: Shortcuts,
    revision: u32,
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

fn publish(rt: &Runtime<State>, previous: &mut String) {
    let m = &rt.state.model;
    for change in m.take_edits() {
        notify("cell-change", &change.to_string());
    }
    if rt.pressing() {
        return;
    }
    let g = &m.grid;
    let data = g.data();
    let state = json!({
        "revision": rt.state.revision, "count": data.len(),
        "firstId": (!data.is_empty()).then(||data.id(0)),
        "lastId": (!data.is_empty()).then(||data.id(data.len()-1)),
        "query": g.query(), "sort":g.layout().sort, "selected": g.selection().collect::<Vec<_>>(),
        "columns":g.column_preferences(), "search":g.search_options()
    })
    .to_string();
    if state != *previous {
        notify("state-change", &state);
        *previous = state;
    }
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
    };
    let mut last = String::new();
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
                        Ok(new) => s.model = new,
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
