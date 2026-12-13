#![forbid(unsafe_code)]
use rune_extras::GridText;
use rune_kit_core::LineChart;
use rune_workbench::*;
use workbench_core::market::{Holding, Portfolio, money};
const APP: &[Spec] = &[
    Spec::new("quotes.step", "Advance one tick", "f6"),
    Spec::new("quotes.play", "Play or pause", "f5"),
    Spec::new("quotes.period", "Change chart period", "mod+t"),
];
struct State {
    keys: Shortcuts,
    look: Appearance,
    model: Portfolio,
    grid: Grid<Holding>,
    running: bool,
    next: f64,
    short: bool,
    hover: Option<usize>,
}
fn grid(rows: Vec<Holding>) -> Grid<Holding> {
    type C = Column<Holding>;
    let data = Data::new(
        rows,
        |r| r.symbol,
        vec![
            C::new(
                "symbol",
                "Ticker",
                |r| r.symbol.into(),
                |a, b| a.symbol.cmp(b.symbol),
            )
            .width(112.),
            C::new(
                "company",
                "Company",
                |r| r.company.into(),
                |a, b| a.company.cmp(b.company),
            ),
            C::new(
                "price",
                "Price",
                |r| money(r.price),
                |a, b| a.price.cmp(&b.price),
            )
            .numeric()
            .width(120.),
            C::new(
                "qty",
                "Shares",
                |r| r.shares.to_string(),
                |a, b| a.shares.cmp(&b.shares),
            )
            .numeric()
            .width(104.),
            C::new(
                "value",
                "Market value",
                |r| money(r.value()),
                |a, b| a.value().cmp(&b.value()),
            )
            .numeric()
            .width(150.),
            C::new(
                "today",
                "Day change",
                |r| money(r.change()),
                |a, b| a.change().cmp(&b.change()),
            )
            .numeric()
            .width(140.),
            C::new(
                "gain",
                "Total gain",
                |r| money(r.gain()),
                |a, b| a.gain().cmp(&b.gain()),
            )
            .numeric()
            .width(138.),
        ],
    )
    .unwrap();
    Grid::new("holdings", data).with_text_style(|r, id, k| {
        if id == "symbol" {
            return Some(GridText::new(k.c.text_accent).mono());
        }
        let n = match id {
            "today" => r.change(),
            "gain" => r.gain(),
            _ => return None,
        };
        Some(GridText::new(if n < 0 { k.c.danger.fg } else { k.c.success.fg }).mono())
    })
}
impl Default for State {
    fn default() -> Self {
        let model = Portfolio::default();
        Self {
            grid: grid(model.holdings.clone()),
            model,
            keys: Shortcuts::new(&[WINDOW, APP], &[shortcuts::GRID]).expect("default bindings"),
            look: Appearance {
                dark: true,
                density: Density::Compact,
            },
            running: false,
            next: 0.,
            short: false,
            hover: None,
        }
    }
}
impl State {
    fn play(&mut self) {
        self.running = !self.running;
        self.next = 0.;
    }
    fn period(&mut self) {
        self.short = !self.short;
        self.hover = None;
    }
    fn step(&mut self) {
        self.model.step();
        self.grid
            .refresh(self.model.holdings.clone())
            .expect("Price ticks retain tickers");
    }
    fn poll(&mut self, now: f64, tx: &mut Tx) -> bool {
        if !self.running {
            return false;
        }
        let due = now >= self.next;
        if due {
            self.step();
            self.next = now + 1.;
        }
        tx.wake_at(self.next);
        due
    }
}
fn signed(n: i64) -> Tone {
    if n < 0 { Tone::Error } else { Tone::Good }
}
// Kit gives each tick label one data band. At 120 points the band can be
// narrower than one digit. Share space between visible ticks instead.
fn tick_strip(d: &Design, width: f32, first: usize, last: usize) -> El {
    let intervals = ((width / 96.).floor() as usize).clamp(1, 8);
    let unit = width / intervals as f32;
    let mut ticks = row().key("equity-ticks").w(width).a11y_hidden();
    for i in 0..=intervals {
        let tick = first + ((last - first) * i + intervals / 2) / intervals;
        let slot = if i == 0 {
            row().w(unit * 0.5).justify_start()
        } else if i == intervals {
            row().w(unit * 0.5).justify_end()
        } else {
            row().w(unit).justify_center()
        };
        ticks = ticks.child(
            slot.child(
                d.caption(format!("T{tick}"))
                    .key(format!("equity-tick-{i}")),
            ),
        );
    }
    row().w_full().justify_end().child(ticks)
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let d = Design::new(s.look, Accent::Pine, cx.window_size());
    let p = &s.model;
    let start = if s.short {
        p.history.len().saturating_sub(20)
    } else {
        0
    };
    let history = &p.history[start..];
    let index = s
        .hover
        .filter(|&v| v < history.len())
        .unwrap_or(history.len() - 1);
    let first = p.tick + 1 - history.len();
    let base = history[0];
    let values = history
        .iter()
        .map(|v| (v - base) as f32 / 100.)
        .collect::<Vec<_>>();
    let plot = LineChart::new("equity")
        .label("Simulated change in portfolio value, dollars")
        .labels((first..=p.tick).map(|n| format!("T{n}")))
        .series_colored("Change", values, d.kit.c.text_accent)
        .max_x_labels(0) // Keep the original band labels for hover and assistive technology.
        .height(if d.narrow || d.height < 520. {
            90.
        } else {
            155.
        })
        .format(|v| {
            if v < 0. {
                format!("−${:.0}", -v)
            } else {
                format!("${v:.0}")
            }
        })
        .line_width(2.5)
        .hovered(s.hover)
        .on_hover(|s: &mut State, i| s.hover = i)
        .build(&d.kit);
    let mut metrics = d
        .line()
        .child(d.metric("Portfolio value", money(p.value()), Tone::Main))
        .child(d.metric("Day change", money(p.today()), signed(p.today())));
    if !d.narrow {
        metrics = metrics.child(d.metric("Total gain", money(p.gain()), signed(p.gain())));
    }
    let toolbar = d
        .line()
        .child(d.status(
            if s.running {
                "Simulated · streaming"
            } else {
                "Simulated · paused"
            },
            if s.running {
                Tone::Good
            } else {
                Tone::Secondary
            },
        ))
        .child(spacer())
        .child(action(
            &d,
            "period",
            if s.short { "Full range" } else { "Last 20" },
            false,
            |s: &mut State| s.period(),
        ))
        .child(
            Button::new("Step")
                .variant(ButtonVariant::Outline)
                .help(s.keys.hint("quotes.step", "Advance one tick"))
                .on_press(|_: &mut State, tx: &mut Tx| tx.dispatch_action("quotes.step"))
                .build(&d.kit)
                .key("tick"),
        )
        .child(action(
            &d,
            "play",
            if s.running { "Pause" } else { "Play" },
            true,
            |s: &mut State| {
                s.play();
            },
        ));
    let mut chart = d.card().gap(6.).child(toolbar).child(plot);
    if let Some(width) = cx.layout_with("equity-plot", |rect| rect[2]) {
        chart = chart.child(tick_strip(&d, width, first, p.tick));
    }
    let chart = chart.child(
        d.caption(format!(
            "T{}    {}    /    {} since T{first}",
            first + index,
            money(history[index]),
            money(history[index] - base)
        ))
        .key("quote"),
    );
    let content = d
        .stack()
        .child(metrics)
        .child(chart)
        .child(d.card().grow(1.).child(Grid::with_density(
            s,
            &d.kit,
            bind!(grid),
            "holdings",
            d.narrow,
            d.density,
        )));
    let mut commands = Actions::new(bind!(keys));
    Grid::actions(s, &mut commands, bind!(grid));
    commands.on("quotes.step", |s, _| s.step());
    commands.on("quotes.play", |s, _| s.play());
    commands.on("quotes.period", |s, _| s.period());
    window(
        s,
        &d,
        bind!(look),
        commands,
        "Paper portfolio",
        "Eight fictional holdings   /   USD   /   One simulated update per second",
        content,
    )
}
fn main() {
    rune::run(AppSpec {
        init: || {
            let mut s = State::default();
            if !rune::is_headless() {
                s.keys.use_local_profile("portfolio");
            }
            s
        },
        poll: Some(State::poll),
        scenes: &[
            ("portfolio", |_| {}),
            ("shortcuts", |s| s.keys.show_settings()),
            ("commands", |s| s.keys.show_commands()),
            ("light", |s| s.look.dark = false),
            ("recent", |s| {
                s.short = true;
                for _ in 0..20 {
                    s.step();
                }
                s.grid.sort("value", true).unwrap();
            }),
        ],
        ..spec("Paper portfolio", view)
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    use rune_workbench::check::*;
    #[test]
    fn stream_refresh_keeps_selection_and_order() {
        let mut u = ui(State::default(), view, 1120.);
        tap(&mut u, "ORBT");
        tap(&mut u, "header/price");
        tap(&mut u, "play");
        u.update(|s, tx| {
            assert!(s.poll(0., tx));
            assert!(!s.poll(0.5, tx));
            assert!(s.poll(1., tx));
        });
        settle(&mut u);
        tap(&mut u, "play");
        u.update(|s, tx| assert!(!s.poll(3., tx)));
        assert_eq!(u.state.model.tick, 62);
        assert!(u.state.grid.selection().any(|k| k == "ORBT"));
        let data = u.state.grid.data();
        assert!((1..data.len()).all(|i| data.row(i - 1).price <= data.row(i).price));
        tap(&mut u, "period");
        assert!(u.state.short);
        tap(&mut u, "tick");
        assert_eq!(u.state.model.tick, 63);
    }
    #[test]
    fn measured_axis_fits_with_short_and_full_history() {
        for width in [480., 1120.] {
            let mut s = State::default();
            for _ in 0..65 {
                s.step();
            }
            let mut u = ui(s, view, width);
            for short in [false, true] {
                u.update(|s, _| s.short = short);
                settle(&mut u);
                let plot = u.presented("equity-plot").unwrap().0;
                let ticks = u.presented("equity-ticks").unwrap().0;
                assert!((ticks[0] - plot[0]).abs() < 1. && (ticks[2] - plot[2]).abs() < 1.);
                assert!(u.presented("equity-tick-1").is_some());
                assert!(
                    u.presented(if short {
                        "equity-band-19"
                    } else {
                        "equity-band-119"
                    })
                    .is_some()
                );
                assert!(
                    u.overflow_warnings().is_empty(),
                    "{:?}",
                    u.overflow_warnings()
                );
            }
        }
    }
    #[test]
    fn scaled_layout() {
        sizes(view, &["holdings", "tick", "play"]);
    }
    #[test]
    fn keyboard_portfolio() {
        let mut u = ui(State::default(), view, 1120.);
        let start = u.state.model.tick;
        press(&mut u, "f6");
        assert_eq!(u.state.model.tick, start + 1);
        press(&mut u, "mod+f");
        key(&mut u, Key::Text("ORBT".into()));
        assert_eq!(u.state.grid.data().len(), 1);
        press(&mut u, "f6");
        assert_eq!(u.state.model.tick, start + 1);
        press(&mut u, "mod+shift+f");
        assert_eq!(u.state.grid.data().len(), 8);
    }
}
