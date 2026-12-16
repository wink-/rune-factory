//! The browser handles I/O. Only this module updates Rune state for a remote page.
use crate::dispatch::{Shipment, State, columns};
use rune::{AppHandle, El, Runtime, row, spacer};
use rune_extras::{
    Bind, Data, Grid, GridLayout,
    design::Design,
    kit::{Button, ButtonVariant},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

thread_local! {
    static HANDLE:RefCell<Option<AppHandle<State>>>=const{RefCell::new(None)};
}
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace=window,js_name=dispatchBridge)]
    fn emit(kind: &str, payload: &str);
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Model {
    editor: bool,
    busy: bool,
    connected: bool,
    error: bool,
    status: String,
    page: u32,
    next: bool,
    undo: bool,
    redo: bool,
    panel: String,
    groups: Vec<Group>,
    pins: Vec<Pin>,
    views: Vec<String>,
    filter: String,
}
#[derive(Deserialize)]
struct Pin {
    id: String,
    line: String,
}
#[derive(Deserialize)]
struct Group {
    label: String,
    summary: String,
}
#[derive(Deserialize)]
struct Update {
    meta: Model,
    rows: Option<Vec<Shipment>>,
    #[serde(default)]
    reset: bool,
    layout: Option<GridLayout>,
    query: Option<String>,
}

fn window(rows: Vec<Shipment>, editor: bool) -> Result<Data<Shipment>, String> {
    let mut fields = columns();
    for c in &mut fields {
        if !editor {
            c.write = None;
        } else if c.id == "charge" {
            c.write = Some(Box::new(|r, v| {
                let raw = v.trim().trim_start_matches('$');
                let (whole, frac) = raw.split_once('.').unwrap_or((raw, ""));
                if whole.is_empty()
                    || !whole
                        .bytes()
                        .chain(frac.bytes())
                        .all(|c| c.is_ascii_digit())
                    || frac.len() > 2
                {
                    return Err("Enter a nonnegative amount with at most two decimals".into());
                }
                r.cents = format!("{whole}{frac:0<2}")
                    .parse::<u32>()
                    .ok()
                    .filter(|n| *n <= 2_000_000_000)
                    .ok_or("Maximum freight is $20,000,000")?;
                Ok(())
            }));
        }
    }
    Data::new(rows, |r| &r.id, fields)
}
pub fn initialize(raw: &str) -> Result<State, JsValue> {
    let update: Update =
        serde_json::from_str(raw).map_err(|_| JsValue::from_str("Invalid shipment page"))?;
    let mut state = State::new(0);
    state.grid = Grid::new(
        "manifest",
        window(update.rows.unwrap_or_default(), update.meta.editor)?,
    )
    .windowed();
    state.live = Some(update.meta);
    Ok(state)
}

pub fn connect(handle: AppHandle<State>) {
    HANDLE.with_borrow_mut(|h| *h = Some(handle));
}

#[wasm_bindgen]
pub fn deliver(raw: String) -> Result<(), JsValue> {
    let mut u: Update =
        serde_json::from_str(&raw).map_err(|e| JsValue::from_str(&e.to_string()))?;
    HANDLE.with_borrow(|slot| {
        if let Some(handle) = slot {
            handle.update(move |s, tx| {
                tx.instant();
                let grid = &mut s.grid;
                grid.set_window_busy(u.meta.busy);
                let result = (|| -> Result<(), String> {
                    if let Some(layout) = u.layout {
                        grid.restore(&layout)?;
                    }
                    if let Some(query) = u.query {
                        grid.search(&query);
                    }
                    if let Some(rows) = u.rows {
                        grid.replace_window(window(rows, u.meta.editor)?, u.reset, tx)?;
                    }
                    Ok(())
                })();
                if let Err(e) = result {
                    u.meta.status = e;
                    u.meta.error = true;
                }
                s.live = Some(u.meta);
            });
        }
    });
    Ok(())
}

pub fn publish(rt: &Runtime<State>, last: &mut String) {
    let grid = &rt.state.grid;
    let msg = json!({
        "query":grid.query(), "layout":grid.layout(),"range":grid.cell_range(),
        "editing":grid.editing(),"typing":rt.presented_focus_key()==Some("input"),
        "overlay":rt.state.keys.settings_open()||rt.state.keys.commands_open(),
        "selected":grid.selection().next(),
        "changed":grid.changed_row().map(|v|json!({"id":v.id,"units":v.units,"cents":v.cents}))
    })
    .to_string();
    if *last != msg {
        emit("state", &msg);
        *last = msg;
    }
}

fn button(d: &Design, label: &str, action: &str, value: Value, disabled: bool) -> El {
    let name = action.to_owned();
    let payload = value.to_string();
    let key = format!("live-{action}-{label}");
    Button::new(label.to_owned())
        .variant(ButtonVariant::Outline)
        .disabled(disabled)
        .on_press(move |_: &mut State| emit(&name, &payload))
        .build(&d.kit)
        .key(key)
}

fn panel(d: &Design, m: &Model, locked: bool) -> El {
    let mut content = rune::col().gap(5.).max_h(175.).scroll(Default::default());
    let line = || row().gap(6.).center_y();
    match m.panel.as_str() {
        "group" => {
            let mut tabs = line();
            for (label, field) in [
                ("Status", "status"),
                ("Service", "mode"),
                ("City", "city"),
                ("All rows", ""),
            ] {
                tabs = tabs.child(button(d, label, "group", json!(field), locked));
            }
            content = content.child(tabs);
            for g in &m.groups {
                content = content.child(
                    line()
                        .child(button(d, &g.label, "filter", json!(g.label), locked))
                        .child(d.caption(&g.summary).shrink()),
                );
            }
        }
        "views" => {
            content = content.child(
                line()
                    .child(button(d, "Save view", "saveView", Value::Null, locked))
                    .child(button(d, "Default view", "reset", Value::Null, locked)),
            );
            for name in &m.views {
                content = content.child(
                    line()
                        .child(button(d, name, "view", json!(name), locked))
                        .child(
                            button(d, "Remove", "deleteView", json!(name), locked)
                                .key(format!("remove-{name}")),
                        ),
                );
            }
        }
        "columns" => {
            content = content.child(d.caption("Show or hide a column group"));
            for (name, fields) in [
                ("Shipment details", ["client", "city"]),
                ("Delivery", ["mode", "status"]),
                ("Amounts", ["units", "charge"]),
            ] {
                content = content.child(button(d, name, "columns", json!(fields), locked));
            }
        }
        "export" => {
            content = content.child(d.caption("Download the full current page"));
            content = content.child(
                line()
                    .child(button(d, "CSV", "export", json!("csv"), locked))
                    .child(button(d, "Excel", "export", json!("xlsx"), locked)),
            );
        }
        _ => {}
    }
    content
}

pub fn view(
    s: &State,
    m: &Model,
    d: &Design,
    b: Bind<State, Grid<Shipment>>,
    controls: El,
    width: f32,
) -> El {
    let locked = m.busy || s.grid.editing();
    let control =
        |label: &str, action: &str, disabled: bool| button(d, label, action, Value::Null, disabled);
    let mut bar = row().gap(6.).center_y();
    if !d.narrow {
        bar = bar.child(d.heading("Shipments")).child(spacer());
    }
    bar = bar
        .child(control("Previous", "back", locked || m.page <= 1))
        .child(d.label(format!("Page {}", m.page)))
        .child(control("Next", "next", locked || !m.next))
        .child(control("Refresh", "refresh", locked));
    if !d.narrow {
        bar = bar.child(control("Sign out", "logout", false));
    }
    let mut body = d.card().grow(1.).min_h(0.).child(bar);
    let mut tools = row().gap(5.).center_y();
    for (label, action, disabled) in [
        ("Group", "group", false),
        ("Fields", "columns", false),
        ("Views", "views", false),
        ("Export", "export", false),
        ("Freeze row", "pin", s.grid.selection().next().is_none()),
        ("Undo", "undo", !m.undo),
        ("Redo", "redo", !m.redo),
    ] {
        if width < 780. && action == "pin" {
            body = body.child(tools);
            tools = row().gap(5.).center_y();
        }
        let el = if matches!(action, "group" | "columns" | "views" | "export") {
            button(d, label, "panel", json!(action), locked || disabled)
        } else {
            control(label, action, locked || disabled)
        };
        tools = tools.child(el);
    }
    if d.narrow {
        tools = tools.child(control("Sign out", "logout", false));
    } else {
        tools = tools.child(spacer()).child(
            Button::new("Commands")
                .variant(ButtonVariant::Outline)
                .on_press(|s: &mut State, tx: &mut rune::Tx| s.keys.open_commands(tx))
                .build(&d.kit)
                .key("commands"),
        );
    }
    body = body.child(tools);
    if !m.panel.is_empty() {
        body = body.child(panel(d, m, locked));
    }
    let mut info = row().center_y().gap(8.);
    if !m.filter.is_empty() {
        info = info.child(button(
            d,
            &format!("{} ×", m.filter),
            "filter",
            json!(""),
            locked,
        ));
    }
    let ink = if m.error {
        d.kit.c.danger.fg
    } else {
        d.kit.c.text_muted
    };
    body = body.child(info.child(d.caption(&m.status).color(ink).shrink().key("live-status")));
    for pin in &m.pins {
        body = body.child(
            row()
                .gap(8.)
                .center_y()
                .child(button(
                    d,
                    &format!("Unfreeze {}", pin.id),
                    "unpin",
                    json!(pin.id),
                    locked,
                ))
                .child(d.label(&pin.line).shrink()),
        );
    }
    body = body.child(Grid::with_density(
        s,
        &d.kit,
        b,
        "Shipments",
        d.narrow,
        d.density,
    ));
    let role = if m.editor { "Editor" } else { "Read only" };
    let connection = if m.connected { "Live" } else { "Connecting" };
    d.frame_with(
        Bind::new(|s: &State| &s.look, |s| &mut s.look),
        "Dispatch",
        &format!("Freight operations   /   {role}   /   {connection}"),
        body,
        Some(controls),
    )
}
