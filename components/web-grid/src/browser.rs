use super::dispatch::{State, view};
use rune::{App, AppSpec, Runtime};
use rune_extras::{ColumnPersistence, ColumnPreferences};
use std::cell::RefCell;
use wasm_bindgen::prelude::{JsValue, wasm_bindgen};
use web_sys::{UrlSearchParams, Window};

fn now() -> f64 {
    web_sys::window().unwrap().performance().unwrap().now()
}
fn param(window: &Window, name: &str) -> Option<String> {
    UrlSearchParams::new_with_str(&window.location().search().ok()?)
        .ok()?
        .get(name)
}
const SEARCH: &str = "dispatch.search.v1";
const PROFILE: &str = "dispatch.keys.v1";

// Scope preferences by data source, independently of renderer or sample row count.
fn column_key(s: &State) -> &'static str {
    if s.live.is_some() {
        "dispatch.columns.v1.live"
    } else if s.snapshot {
        "dispatch.columns.v1.snapshot"
    } else {
        "dispatch.columns.v1.sample"
    }
}

// Instrument only explicit test URLs. The regular grid never walks the element tree.
#[derive(Default)]
struct Samples {
    build_ms: f64,
    first_ms: f64,
    elements: usize,
    drawn: usize,
    frames: Vec<f64>,
    last: serde_json::Value,
}
thread_local! {static SAMPLES: RefCell<Samples>=RefCell::default();}
fn initialize() -> State {
    let w = web_sys::window().unwrap();
    let n = match param(&w, "rows").as_deref() {
        Some("1000") => 1000,
        Some("10000") => 10_000,
        Some("1000000") => 1_000_000,
        _ => 100_000,
    };
    prepare(now(), State::new(n))
}

fn prepare(start: f64, mut s: State) -> State {
    let w = web_sys::window().unwrap();
    SAMPLES.with_borrow_mut(|m| m.build_ms = now() - start);
    if let Ok(Some(store)) = w.local_storage()
        && let Ok(Some(prefs)) = store.get_item(PROFILE)
        && s.keys.import(&prefs).is_err()
    {
        s.grid.message = "Saved shortcuts could not be loaded".into();
    }
    if let Ok(Some(store)) = w.local_storage()
        && let Ok(Some(prefs)) = store.get_item(SEARCH)
        && let Ok(options) = serde_json::from_str(&prefs)
    {
        s.grid.set_search_options(options);
    }
    if s.grid.column_persistence() != ColumnPersistence::NONE
        && let Ok(Some(store)) = w.local_storage()
        && let Ok(Some(raw)) = store.get_item(column_key(&s))
        && !serde_json::from_str(&raw).is_ok_and(|prefs| s.grid.restore_columns(&prefs).is_ok())
    {
        // Ignore corrupt data or a removed column without losing other preferences.
        let _ = store.remove_item(column_key(&s));
    }
    s
}

fn measure(rt: &Runtime<State>) {
    let time = now();
    SAMPLES.with_borrow_mut(|m| {
        if m.drawn == 0 {
            m.first_ms = time;
            m.elements = rt.elements().len();
        }
        m.drawn += 1;
        if m.frames.len() < 4096 {
            m.frames.push(time);
        }
        let s = &rt.state;
        let data = s.grid.data();
        let first = (!data.is_empty()).then(|| data.row(0));
        m.last = serde_json::json!({
            "at":time,"total":data.total(),"rows":data.len(),
            "first":first.map(|r|&r.id),"units":first.map(|r|r.units),"cents":first.map(|r|r.cents),
            "selected":s.grid.selection().next(),"message":s.grid.message,
            "focus":rt.presented_focus_key(),"dark":s.look.dark,
            "settings":s.keys.settings_open(),"commands":s.keys.commands_open(),
            "searchKey":s.keys.label("grid.search"), "searchOptions":s.grid.search_options()
        });
    });
}

#[wasm_bindgen]
pub fn report() -> String {
    SAMPLES.with_borrow_mut(|m| {
        serde_json::json!({
            "buildMs":m.build_ms,"firstMs":m.first_ms,"elements":m.elements,
            "drawn":m.drawn,"state":m.last,"frames":std::mem::take(&mut m.frames)
        })
        .to_string()
    })
}

#[wasm_bindgen]
pub fn start(snapshot: Option<String>, session: Option<String>) -> Result<(), JsValue> {
    let w = web_sys::window().unwrap();
    let probe = param(&w, "probe").as_deref() == Some("1");
    let mut last = None;
    let mut first = true;
    let spec = AppSpec::new("Dispatch", (1280., 800.), initialize, view);
    let live = session.is_some();
    let app = if let Some(json) = session {
        let started = now();
        let state = super::live::initialize(&json)?;
        spec.with_state(prepare(started, state))
    } else if let Some(json) = snapshot {
        let started = now();
        let state =
            State::from_json(&json).map_err(|_| JsValue::from_str("Invalid shipment data"))?;
        spec.with_state(prepare(started, state))
    } else {
        App::new(spec)
    };
    if live {
        super::live::connect(app.handle());
    }
    let mut previous = String::new();
    let mut last_options = None;
    let mut last_columns: Option<ColumnPreferences> = None;
    app.on_frame_drawn(move |rt| {
        if live {
            super::live::publish(rt, &mut previous);
        }
        if probe {
            measure(rt);
        }
        if first {
            first = false;
            if let Some(d) = w.document()
                && let Some(el) = d.get_element_by_id("boot")
            {
                el.remove();
            }
        }
        // Save the final divider position, not intermediate steps in a drag.
        let grid = &rt.state.grid;
        if !rt.pressing() && grid.column_persistence() != ColumnPersistence::NONE {
            let previous = last_columns.get_or_insert_with(|| grid.column_preferences());
            if grid.columns_changed(previous) {
                *previous = grid.column_preferences();
                if let Ok(Some(store)) = w.local_storage() {
                    let key = column_key(&rt.state);
                    if previous.is_empty() {
                        let _ = store.remove_item(key);
                    } else if let Ok(raw) = serde_json::to_string(previous) {
                        let _ = store.set_item(key, &raw);
                    }
                }
            }
        }
        let options = grid.search_options();
        if last_options
            .replace(options)
            .is_some_and(|old| old != options)
            && let Ok(Some(store)) = w.local_storage()
            && let Ok(raw) = serde_json::to_string(&options)
        {
            let _ = store.set_item(SEARCH, &raw);
        }
        let keys = &rt.state.keys;
        if keys.settings_open() {
            let current = keys.export();
            if last.as_ref().is_some_and(|prior| *prior != current)
                && let Ok(Some(store)) = w.local_storage()
            {
                let _ = store.set_item(PROFILE, &current);
            }
            last = Some(current);
        }
    })
    .run();
    Ok(())
}
