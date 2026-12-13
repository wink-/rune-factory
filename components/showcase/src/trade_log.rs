//! Fictional fills shared by the desktop showcase and the local WASM demo.
use rune::{El, col, row, text};
use rune_extras::{Bind, CivilDate, DateRange, DateRangePicker, kit::Kit};

pub fn picker() -> DateRangePicker {
    DateRangePicker::new("trade-dates", "Trade dates", date("2024-02-29"), None)
}

fn date(iso: &str) -> CivilDate {
    iso.parse().expect("valid fixture date")
}

pub fn visible(
    range: Option<DateRange>,
) -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    [
        ("2023-12-29", "MICA", "Buy 12"),
        ("2024-01-02", "LUMA", "Sell 4"),
        ("2024-02-01", "ORBI", "Buy 9"),
        ("2024-02-23", "MICA", "Sell 6"),
        ("2024-02-29", "LUMA", "Buy 15"),
        ("2024-03-01", "ORBI", "Sell 3"),
    ]
    .into_iter()
    .filter(move |(iso, _, _)| range.is_none_or(|r| r.contains(date(iso))))
}

pub fn panel<S: 'static>(
    state: &S,
    kit: &Kit,
    bind: Bind<S, DateRangePicker>,
    width: f32,
    layers: &mut Vec<El>,
) -> El {
    let range = (bind.get)(state).committed();
    let count = visible(range).count();
    let mut log = col().gap(3.).child(
        text(format!("{count} of 6 trades"))
            .key("trade-count")
            .role("status")
            .font(kit.ty.body_medium)
            .color(kit.c.text_weak),
    );
    for (iso, symbol, side) in visible(range) {
        log = log.child(
            row()
                .gap(12.)
                .px(10.)
                .h(33.)
                .center_y()
                .radius(6.)
                .fill(kit.c.bg_deep)
                .child(text(iso).color(kit.c.text_weak).w(92.))
                .child(text(symbol).color(kit.c.text_strong).w(48.))
                .child(text(side).color(kit.c.text_base)),
        );
    }
    col()
        .gap(12.)
        .child(row().child(DateRangePicker::view(state, kit, bind, width, layers)))
        .child(log)
}
