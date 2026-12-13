use rune::{AppSpec, Cx, El, col, row, spacer, text};
use rune_extras::{
    Bind, DateRangePicker,
    kit::{Button, Kit, root},
};
use wasm_bindgen::prelude::*;

struct TradeLog {
    dates: DateRangePicker,
    dark: bool,
}

impl Default for TradeLog {
    fn default() -> Self {
        Self {
            dates: super::trade_log::picker(),
            dark: true,
        }
    }
}

fn view(state: &TradeLog, cx: &mut Cx<TradeLog>) -> El {
    let kit = Kit::neutral(state.dark);
    let mut layers = Vec::new();
    let panel = super::trade_log::panel(
        state,
        &kit,
        Bind::new(|s: &TradeLog| &s.dates, |s| &mut s.dates),
        cx.window_size().0,
        &mut layers,
    );
    let theme = Button::new(if state.dark { "Light" } else { "Dark" })
        .on_press(|s: &mut TradeLog, _: &mut rune::Tx| s.dark = !s.dark)
        .build(&kit)
        .key("theme");
    root(
        col()
            .padding(16.)
            .gap(12.)
            .fill(kit.c.bg_base)
            .child(
                row()
                    .center_y()
                    .child(
                        text("Trade log")
                            .font(kit.ty.body_medium)
                            .color(kit.c.text_strong),
                    )
                    .child(spacer())
                    .child(theme),
            )
            .child(text("Six fictional fills").color(kit.c.text_weak))
            .child(panel),
        layers,
    )
}

#[wasm_bindgen]
pub fn start(dark: bool) {
    let spec =
        AppSpec::new("Trade log", (900., 700.), TradeLog::default, view).with_state(TradeLog {
            dark,
            ..TradeLog::default()
        });
    spec.run();
}
