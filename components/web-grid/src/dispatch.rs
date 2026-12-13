//! Shipment manifest. The browser and the offline Runtime use the same view.
use rune::{Cx, El, row, spacer};
use rune_extras::{
    Bind, Column, Data, Grid, GridText,
    design::{Accent, Appearance, Density, Design},
    kit::{Button, ButtonVariant},
    shortcuts::{Actions, GRID, Shortcuts},
};

use std::borrow::Cow;

#[derive(Clone, serde::Deserialize)]
pub struct Shipment {
    pub id: String,
    client: Cow<'static, str>,
    destination: Cow<'static, str>,
    mode: Cow<'static, str>,
    status: Cow<'static, str>,
    pub units: u32,
    pub cents: u32,
}
const CLIENTS: [&str; 10] = [
    "Aster Office",
    "Fjord Supply",
    "Linden & Co.",
    "Nori Works",
    "Studio Nine",
    "Arc Press",
    "Tempo Retail",
    "Bluebird Co.",
    "Alder Audio",
    "Terra Goods",
];
const CITIES: [&str; 9] = [
    "Boston",
    "Montréal",
    "Seattle",
    "Austin",
    "Chicago",
    "Denver",
    "San Diego",
    "Portland",
    "New York",
];
const STATUS: [&str; 6] = [
    "In transit",
    "Delivered",
    "Pending",
    "In transit",
    "Delayed",
    "Delivered",
];
fn shipment(i: usize) -> Shipment {
    let seed = (i as u32).wrapping_mul(2654435761);
    Shipment {
        id: format!("SH-{i:06}"),
        client: CLIENTS[i % CLIENTS.len()].into(),
        destination: CITIES[(i * 7 + i / 11) % CITIES.len()].into(),
        mode: ["Ground", "Air", "Express", "Ground"][(i + i / 7) % 4].into(),
        status: STATUS[(i + i / 13) % STATUS.len()].into(),
        units: 1 + (seed >> 12) % 480,
        cents: 3000 + seed % 875000,
    }
}
fn charges(r: &Shipment) -> String {
    format!("${}.{:02}", r.cents / 100, r.cents % 100)
}
pub(crate) fn columns() -> Vec<Column<Shipment>> {
    type C = Column<Shipment>;
    vec![
        C::new("id", "Shipment", |s| s.id.clone(), |a, b| a.id.cmp(&b.id)).width(128.),
        C::new(
            "client",
            "Customer",
            |s| s.client.to_string(),
            |a, b| a.client.cmp(&b.client),
        ),
        C::new(
            "city",
            "Destination",
            |s| s.destination.to_string(),
            |a, b| a.destination.cmp(&b.destination),
        ),
        C::new(
            "mode",
            "Service",
            |s| s.mode.to_string(),
            |a, b| a.mode.cmp(&b.mode),
        )
        .width(120.),
        C::new(
            "status",
            "Status",
            |s| s.status.to_string(),
            |a, b| a.status.cmp(&b.status),
        )
        .width(128.),
        C::new(
            "units",
            "Units",
            |s| s.units.to_string(),
            |a, b| a.units.cmp(&b.units),
        )
        .numeric()
        .width(100.)
        .editable(|row, text| {
            row.units = text
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|n| (1..=9999).contains(n))
                .ok_or("Enter 1 to 9999 units")?;
            Ok(())
        }),
        C::new("charge", "Freight", charges, |a, b| a.cents.cmp(&b.cents))
            .numeric()
            .width(128.),
    ]
}

pub struct State {
    pub look: Appearance,
    pub keys: Shortcuts,
    pub grid: Grid<Shipment>,
    snapshot: bool,
    #[cfg(target_arch = "wasm32")]
    pub live: Option<super::live::Model>,
}
impl State {
    pub fn new(rows: usize) -> Self {
        Self::manifest((0..rows).map(shipment).collect(), false).expect("distinct shipment IDs")
    }
    pub fn from_json(json: &str) -> Result<Self, String> {
        let records: Vec<Shipment> =
            serde_json::from_str(json).map_err(|_| "Expected an array of shipment records")?;
        if records.iter().any(|r| !(1..=9999).contains(&r.units)) {
            return Err("Invalid shipment quantity".into());
        }
        Self::manifest(records, true)
    }
    fn manifest(records: Vec<Shipment>, snapshot: bool) -> Result<Self, String> {
        let mut data = Data::new(records, |r| &r.id, columns())?;
        data.set_u32_sort_key("units", |r| r.units)?;
        data.set_u32_sort_key("charge", |r| r.cents)?;
        Ok(Self {
            snapshot,
            #[cfg(target_arch = "wasm32")]
            live: None,
            look: Appearance {
                dark: false,
                density: Density::Compact,
            },
            keys: Shortcuts::new(&[GRID], &[]).expect("valid manifest actions"),
            grid: Grid::new("manifest", data).with_text_style(|s, id, k| match id {
                "id" => Some(GridText::new(k.c.text_accent).mono()),
                "status" => Some(GridText::new(match s.status.as_ref() {
                    "Delivered" => k.c.success.fg,
                    "Delayed" => k.c.danger.fg,
                    "Pending" => k.c.warning.fg,
                    "In transit" => k.c.text_accent,
                    _ => k.c.text_base,
                })),
                _ => None,
            }),
        })
    }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let d = Design::new(s.look, Accent::Ocean, cx.window_size());
    let k = &d.kit;
    let b = Bind::new(|s: &State| &s.grid, |s| &mut s.grid);
    let mut actions = Actions::new(Bind::new(|s: &State| &s.keys, |s| &mut s.keys));
    Grid::actions(s, &mut actions, b);
    #[cfg(target_arch = "wasm32")]
    if let Some(live) = &s.live {
        let controls = actions.button(s, k);
        let frame = super::live::view(s, live, &d, b, controls, cx.window_size().0);
        return actions.wrap(s, k, frame);
    }
    let mut bar = row().gap(10.).center_y().child(d.heading("Shipments"));
    if !d.narrow {
        bar = bar.child(d.caption("Edit units in place  ·  Changes last until reload"));
    } else if s.snapshot {
        bar = bar.child(d.caption("Local edits"));
    }
    bar = bar.child(spacer()).child(
        Button::new("Commands")
            .variant(ButtonVariant::Outline)
            .help(s.keys.hint("app.commands", "Commands"))
            .on_press(|s: &mut State, tx: &mut rune::Tx| s.keys.open_commands(tx))
            .build(k)
            .key("commands"),
    );
    let body = d
        .card()
        .grow(1.)
        .min_h(0.)
        .child(bar)
        .child(Grid::with_density(
            s,
            k,
            b,
            "Shipments",
            d.narrow,
            d.density,
        ));
    let controls = actions.button(s, k);
    let frame = d.frame_with(
        Bind::new(|s: &State| &s.look, |s| &mut s.look),
        "Dispatch",
        if s.snapshot {
            "Freight operations   /   API snapshot"
        } else {
            "Freight operations   /   Sample manifest"
        },
        body,
        Some(controls),
    );
    actions.wrap(s, k, frame)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tap(ui: &mut rune::Runtime<State>, key: &str) {
        let (x, y) = ui.find(key).unwrap_or_else(|| panic!("Missing {key}"));
        ui.pointer_down(x, y);
        ui.pointer_up(x, y);
        ui.frame(0.);
        ui.settle_all();
        ui.frame(1. / 60.);
    }
    #[test]
    fn search_options_reapply_the_query_and_layout_without_saving_text() {
        let mut state = State::new(1000);
        state.grid.search("off port");
        let mut ui = rune::Runtime::new(state, view, (1280., 800.), rune::Env::new(false, 1.));
        ui.frame(0.);
        ui.settle_all();
        assert_eq!(ui.state.grid.data().len(), 12);
        assert!(ui.state.grid.search_options().highlight_matches);
        tap(&mut ui, "manifest-search-options");
        tap(&mut ui, "manifest-highlight");
        assert!(!ui.state.grid.search_options().highlight_matches);
        assert_eq!(ui.state.grid.data().len(), 12);
        tap(&mut ui, "manifest-mode-false");
        assert!(ui.state.grid.data().is_empty());
        let layout = ui.state.grid.layout();
        let mut saved = serde_json::to_value(&layout).unwrap();
        assert!(!saved.to_string().contains("off port"));
        tap(&mut ui, "manifest-mode-true");
        assert_eq!(ui.state.grid.data().id(0), "SH-000010");
        ui.state.grid.restore(&layout).unwrap();
        assert!(ui.state.grid.data().is_empty());
        saved.as_object_mut().unwrap().remove("search_options");
        ui.state
            .grid
            .restore(&serde_json::from_value(saved).unwrap())
            .unwrap();
        assert_eq!(ui.state.grid.search_options(), Default::default());
        assert_eq!(ui.state.grid.data().len(), 12);
    }

    #[test]
    fn column_controls_stay_together_at_phone_and_wide_widths() {
        for width in [390., 1912.] {
            let mut ui = rune::Runtime::new(
                State::new(40),
                view,
                (width, 800.),
                rune::Env::new(false, 1.),
            );
            ui.frame(0.);
            ui.settle_all();
            tap(&mut ui, "manifest-columns");
            for col in ["id", "client", "city", "mode", "status", "units", "charge"] {
                let rect = |name: &str| ui.presented(&format!("manifest-{name}-{col}")).unwrap().0;
                let [x, y, w, h] = rect("column");
                let [sx, sy, sw, sh] = rect("sort");
                let [hx, _, hw, _] = rect("toggle");
                assert!(
                    x >= 0.
                        && w > 0.
                        && sx > x
                        && sx - x < 160.
                        && hx >= sx + sw - 1.
                        && hx + hw <= width
                        && hx + hw - x <= 340.,
                    "{width} {col} {x} {sx} {hx} {hw}"
                );
                assert!((y + h / 2. - sy - sh / 2.).abs() < 1.);
            }
            tap(&mut ui, "manifest-toggle-city");
            assert_eq!(ui.state.grid.layout().hidden, ["city"]);
        }
    }
    #[test]
    fn snapshot_checks_quantities_and_identity() {
        let row = r#"{"id":"A","client":"North","destination":"Québec","mode":"Air","status":"Packed","units":12,"cents":1234}"#;
        let json = format!("[{row}]");
        let mut s = State::from_json(&json).unwrap();
        s.grid.search("QUÉBEC");
        assert_eq!(s.grid.data().row(0).units, 12);
        assert!(State::from_json(&format!("[{row},{row}]")).is_err());
        assert!(State::from_json(&json.replace(":12,", ":0,")).is_err());
        assert!(State::from_json("[{}]").is_err());
        assert!(State::from_json("[]").unwrap().grid.data().is_empty());
    }
    #[test]
    fn browser_view_bounds_and_validation() {
        for width in [390., 480., 1280.] {
            let mut u = rune::Runtime::new(
                State::new(1000),
                view,
                (width, 720.),
                rune::Env::new(false, 1.),
            );
            u.frame(0.);
            u.settle_all();
            for key in [
                "manifest",
                "manifest-search",
                "commands",
                "open-keys",
                "theme",
                "density",
                "manifest-copy",
            ] {
                let [x, y, w, h] = u
                    .presented(key)
                    .unwrap_or_else(|| panic!("missing {key}"))
                    .0;
                assert!(
                    x >= -0.5
                        && y >= -0.5
                        && w > 0.
                        && h > 0.
                        && x + w <= width + 0.5
                        && y + h <= 720.5,
                    "{key} {width} [{x},{y},{w},{h}]"
                );
            }
            assert!(u.state.grid.begin_edit("SH-000001", "units"));
            assert!(u.state.grid.submit_edit("0").is_err());
            u.state.grid.submit_edit("81").unwrap();
            u.state.grid.search("Montréal");
            assert!(!u.state.grid.data().is_empty());
            assert_eq!(u.state.grid.data().get("SH-000001").unwrap().units, 81);
        }
    }
}
