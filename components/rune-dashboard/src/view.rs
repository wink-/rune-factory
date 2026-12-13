use super::*;
use Kind::*;
use charts::{
    Chart, color,
    design::Design,
    kit::{Button, ButtonVariant},
    rune::{El, Phase, col, el, row, spacer},
};
fn number(n: f64, unit: &str) -> String {
    let v = n.abs();
    let (div, suffix) = if v >= 1e9 {
        (1e9, "B")
    } else if v >= 1e6 {
        (1e6, "M")
    } else if v >= 1e4 {
        (1e3, "k")
    } else {
        (1., "")
    };
    let value = if div > 1. {
        format!("{:.1}", v / div)
    } else if unit.is_empty() && v.fract() == 0. {
        format!("{v:.0}")
    } else {
        format!("{v:.2}")
    };
    let sign = if n < 0. { "−" } else { "" };
    if unit == "$" {
        format!("{sign}${value}{suffix}")
    } else {
        format!("{sign}{value}{suffix}{unit}")
    }
}
fn button<S: 'static>(
    d: &Design,
    slot: usize,
    id: &'static str,
    label: &str,
    txt: &str,
    send: fn(&mut S, Action),
) -> El {
    Button::new(txt.to_owned())
        .variant(ButtonVariant::Ghost)
        .on_press(move |s: &mut S| send(s, Action::Command(slot, id)))
        .build(&d.kit)
        .key(format!("control-{id}"))
        .label(format!("{label} chart {}", slot + 1))
}
struct PanelView<'a, S> {
    d: &'a Design,
    board: &'a Dashboard,
    dark: bool,
    send: fn(&mut S, Action),
    height: f32,
}
impl<S: 'static> PanelView<'_, S> {
    fn render(&self, i: usize, w: f32) -> El {
        let Self {
            d,
            board,
            dark,
            send,
            height,
        } = *self;
        let spec = &board.layout.panels[i];
        let series = &board.data.plots[i];
        let v = &board.views[i];
        let n = series.points.len();
        let range = v.range(n);
        let zoom = range.len() < n;
        let radial = matches!(
            spec.kind,
            Pie | Donut | Treemap | Heatmap | Radar | Gauge | Funnel
        );
        let legend = radial && w >= 410.;
        let tight = w < 495.;
        let mut card = d.card().gap(5.).w(w).h(height).key(format!("chart-{i}"));
        let controls = |id, label: &str, txt: &str| button(d, i, id, label, txt, send);
        let mut head = row()
            .center_y()
            .gap(4.)
            .min_w(0.)
            .child(
                el().size(4., if v.brush.is_some() { 24. } else { 14. })
                    .radius(2.)
                    .fill(if board.active == i {
                        d.kit.c.text_accent
                    } else {
                        d.kit.c.border_base
                    }),
            )
            .child(d.heading(&spec.title))
            .child(spacer());
        if d.narrow {
            head = head.child(controls("switch", "Switch", "⇄"))
        }
        if !radial && !tight {
            if zoom {
                head = head
                    .child(controls("left", "Pan left", "‹"))
                    .child(controls("right", "Pan right", "›"));
            }
            head = head
                .child(controls("in", "Zoom in", "+"))
                .child(controls("out", "Zoom out", "−"));
        }
        if zoom {
            head = head.child(controls("fit", "Reset", "Fit"));
            if spec.operation != "ohlc" && spec.axis != "@time" && !tight {
                head = head.child(controls("range", "Filter range", "Filter"))
            }
        }
        head = head.child(controls("configure", "Configure", "Edit"));
        card = card.child(head);
        if n == 0 {
            let msg = if !series.error.is_empty() {
                series.error.as_str()
            } else if board.data.generation == 0 {
                "Loading chart…"
            } else {
                "No observations"
            };
            return card.child(col().grow(1.).center().child(d.caption(msg)));
        }
        let focus = v
            .focus
            .filter(|x| range.contains(x))
            .or_else(|| series.selected.iter().copied().find(|x| range.contains(x)));
        let index = focus.unwrap_or(if matches!(spec.kind, Candle | Volume | Area | Line) {
            range.end - 1
        } else {
            range.start
        });
        let item = &series.points[index];
        let val = |n| number(n, &series.unit);
        let label = |n| number(n, &series.second_unit);
        let details = if spec.kind == Candle {
            if tight {
                format!(
                    "Close {}  ·  Vol {}",
                    val(item.value),
                    number(item.other, "")
                )
            } else {
                format!(
                    "O {}   H {}   L {}   C {}   Vol {}",
                    val(item.open),
                    val(item.high),
                    val(item.low),
                    val(item.value),
                    number(item.other, "")
                )
            }
        } else if matches!(spec.kind, Grouped | Stacked | Scatter | Bubble) {
            format!(
                "{}   /   {}   ·   {}",
                val(item.value),
                label(item.other),
                series.legend
            )
        } else if spec.axis == "@time" && n == 1 {
            format!("{} req/s  ·  Waiting for updates", val(item.value))
        } else if !series.note.is_empty() && focus.is_none() {
            series.note.clone()
        } else {
            format!("{}   ·   {}", val(item.value), series.legend)
        };
        let info = if series.ticker.is_empty() {
            item.label.clone()
        } else {
            format!("{}   {}", series.ticker, item.label)
        };
        let mut readout = d.line().child(d.label(info));
        if matches!(spec.kind, Grouped | Stacked)
            && !tight
            && let Some((a, b)) = series.legend.split_once(" / ")
        {
            for (c, key, value) in [
                (
                    if i == 0 {
                        d.kit.c.text_accent
                    } else {
                        color(1, dark)
                    },
                    a,
                    val(item.value),
                ),
                (color(2, dark), b, label(item.other)),
            ] {
                readout = readout
                    .child(el().size(8., 8.).radius(2.).fill(c))
                    .child(d.caption(format!("{key} {value}")));
            }
        } else {
            readout = readout.child(d.caption(details));
        }
        card = card.child(readout);
        let h = height - 2. * (d.gap + 4.) - if radial { 55. } else { 78. };
        let plot_width = (w
            - 2. * (d.gap + 4.)
            - if legend {
                w * 0.44
            } else if radial {
                0.
            } else {
                76.
            })
        .max(40.);
        let chart = Chart {
            width: plot_width,
            height: h,
            kind: spec.kind,
            data: &series.points,
            viewport: v,
            selected: &series.selected,
            dark,
            accent: if i == 0 {
                d.kit.c.text_accent
            } else {
                color(1, dark)
            },
            grid: d.kit.c.border_weak,
        };
        let painting = chart.paint();
        let mut body = row().h(h).gap(8.).min_w(0.);
        if let Some((a, b)) = painting.bounds {
            body = body.child(
                col()
                    .w(64.)
                    .h(if spec.kind == Candle { h * 0.76 } else { h })
                    .justify_between()
                    .child(d.caption(val(b)))
                    .child(d.caption(val((a + b) / 2.)))
                    .child(d.caption(val(a))),
            );
        }
        let name = format!("Plot {} {}", i + 1, spec.title);
        body = body
            .child(painting.interactive(&name, move |s: &mut S, g| send(s, Action::Input(i, g))));
        if legend {
            let rows = ((h / 23.) as usize).max(1);
            let mut list = col().w(w * 0.44 - 8.).gap(2.);
            let start = index
                .saturating_sub(rows / 2)
                .max(range.start)
                .min(range.end.saturating_sub(rows).max(range.start));
            for j in (start..range.end).take(rows) {
                let point = &series.points[j];
                let swatch = if spec.kind == Heatmap {
                    chart.accent
                } else {
                    color(j, dark)
                };
                list = list.child(
                    row()
                        .h(21.)
                        .gap(7.)
                        .center_y()
                        .key(format!("legend-{j}"))
                        .child(el().size(8., 8.).radius(3.).fill(chart.ink(j, swatch)))
                        .child(d.caption(&point.label))
                        .child(spacer())
                        .child(d.label(val(point.value)))
                        .role("button")
                        .label(format!("Filter {} in chart {}", point.label, i + 1))
                        .on_press(move |s: &mut S| {
                            send(s, Action::Input(i, Gesture::Hover(Some(j))));
                            send(s, Action::Command(i, "select"));
                        }),
                );
            }
            body = body.child(list)
        }
        card = card.child(body);
        if !radial {
            let mut ticks = row().gap(5.).min_w(0.).child(el().w(64.));
            if matches!(spec.kind, Scatter | Bubble) {
                let points = &series.points[range.clone()];
                let a = points.iter().map(|p| p.other).fold(f64::INFINITY, f64::min);
                let b = points
                    .iter()
                    .map(|p| p.other)
                    .fold(f64::NEG_INFINITY, f64::max);
                ticks = ticks
                    .child(d.caption(label(a)))
                    .child(spacer())
                    .child(d.caption(&series.legend))
                    .child(spacer())
                    .child(d.caption(label(b)));
            } else if plot_width / range.len() as f32 >= 64. {
                ticks = row().child(el().w(72.));
                for j in range.clone() {
                    ticks = ticks.child(
                        row()
                            .w(plot_width / range.len() as f32)
                            .center()
                            .child(d.caption(&series.points[j].label)),
                    );
                }
            } else {
                let count = range
                    .len()
                    .min((plot_width / 100.).floor().max(2.) as usize);
                for k in 0..count {
                    let j = range.start + k * (range.len() - 1) / (count - 1).max(1);
                    if k > 0 {
                        ticks = ticks.child(spacer())
                    }
                    ticks = ticks.child(d.caption(&series.points[j].label));
                }
            }
            card = card.child(ticks)
        }
        card
    }
}
pub fn view<S: 'static>(board: &Dashboard, d: &Design, dark: bool, send: fn(&mut S, Action)) -> El {
    let height = board
        .layout
        .height
        .min((d.height - if d.narrow { 420. } else { 315. }).max(184.));
    let panel = PanelView {
        d,
        board,
        dark,
        send,
        height,
    };
    let width = d.width;
    let mut panels = row().h(height).min_w(0.);
    if d.narrow {
        panels = panels.child(panel.render(board.active, width))
    } else {
        let split = board
            .layout
            .split
            .clamp((340. / width).min(0.5), (1. - 340. / width).max(0.5));
        let left = (width - 14.) * split;
        let drag = col()
            .w(14.)
            .h(height)
            .center()
            .key("resize-panels")
            .label("Resize charts")
            .role("separator")
            .child(el().size(4., 34.).radius(2.).fill(d.kit.c.border_base))
            .on_drag(move |s: &mut S, p, _| {
                if p.phase == Phase::Down {
                    p.data = split
                }
                send(
                    s,
                    Action::Split(if p.cancelled() {
                        p.data
                    } else {
                        p.data + p.dx / (width - 14.)
                    }),
                )
            });
        panels = panels
            .child(panel.render(0, left))
            .child(drag)
            .child(panel.render(1, width - left - 14.))
    }
    let resize = row()
        .h(12.)
        .w_full()
        .center()
        .key("resize-height")
        .label("Resize chart height")
        .role("separator")
        .child(el().size(42., 4.).radius(2.).fill(d.kit.c.border_base))
        .on_drag(move |s: &mut S, p, _| {
            if p.phase == Phase::Down {
                p.data = height
            }
            send(
                s,
                Action::Height(if p.cancelled() { p.data } else { p.data + p.dy }),
            )
        });
    col()
        .key("dashboard")
        .h(height + 12.)
        .child(panels)
        .child(resize)
}
