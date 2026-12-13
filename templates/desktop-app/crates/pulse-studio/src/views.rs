use rune::{Cx, El, ScrollSpec, TextStyle, col, el, row, spacer, text};
use rune_kit_core::{Button, ButtonVariant, Switch};

use pulse_core::{Health, Service, issue_count, services};

use crate::components::{label, latency_history, signal, status};
use crate::{State, Theme};

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = Theme::new(s.light);
    let compact = cx.window_size().0 < 670.0;
    let data = services(s.recovered);
    let issues = issue_count(&data);
    let header = row()
        .w_full()
        .center_y()
        .gap(11.0)
        .child(signal(t.good))
        .child(
            label(crate::APP_TITLE, 19.0, 680.0, t.ink)
                .truncate()
                .shrink(),
        )
        .child(spacer())
        .child(
            Switch::new(!s.light)
                .label("Dark mode")
                .flat()
                .on_toggle(|s: &mut State| s.light = !s.light)
                .build(&t.kit)
                .key("theme"),
        );

    let mut list = col()
        .key("services")
        .w_full()
        .radius(14.0)
        .fill(t.panel)
        .border(1.0, t.line)
        .scroll(ScrollSpec::default())
        .min_h(0.0)
        .shrink();
    let mut count = 0;
    for service in data
        .iter()
        .filter(|item| !s.issues_only || item.health() != Health::Healthy)
    {
        if count > 0 {
            list = list.child(el().h(1.0).w_full().fill(t.line));
        }
        list = list.child(service_row(&t, service, compact));
        count += 1;
    }
    if count == 0 {
        list = list.child(
            col()
                .key("empty")
                .h(144.0)
                .center()
                .gap(8.0)
                .child(signal(t.good))
                .child(label("All services are healthy", 16.0, 600.0, t.ink))
                .child(label(
                    "Turn off Issues only to see all services.",
                    13.0,
                    430.0,
                    t.muted,
                )),
        );
    }

    let footer = row()
        .key("footer")
        .center_y()
        .justify_between()
        .w_full()
        .child(
            label(
                concat!("v", env!("CARGO_PKG_VERSION")),
                12.0,
                500.0,
                t.muted,
            )
            .key("version"),
        )
        .child(label("Offline demo  /  24 samples", 12.0, 460.0, t.muted));
    col()
        .w_full()
        .h_full()
        .padding(if compact { 16.0 } else { 30.0 })
        .gap(20.0)
        .fill(t.canvas)
        .child(header)
        .child(summary(&t, issues, data.len(), compact))
        .child(
            row()
                .center_y()
                .justify_between()
                .w_full()
                .child(label("Services", 16.0, 630.0, t.ink))
                .child(
                    Switch::new(s.issues_only)
                        .label("Issues only")
                        .flat()
                        .on_toggle(|s: &mut State| s.issues_only = !s.issues_only)
                        .build(&t.kit)
                        .key("filter"),
                ),
        )
        .child(list)
        .child(spacer())
        .child(footer)
}

fn summary(t: &Theme, issues: usize, total: usize, compact: bool) -> El {
    let title = if issues == 0 {
        "All systems healthy".to_string()
    } else {
        format!("{} of {total} healthy", total - issues)
    };
    let subtitle = match issues {
        0 => "All checks passed".to_owned(),
        1 => "1 service needs attention".to_owned(),
        _ => format!("{issues} services need attention"),
    };
    let copy = col()
        .gap(4.0)
        .shrink()
        .child(label(title, if compact { 23.0 } else { 31.0 }, 650.0, t.ink).key("headline"))
        .child(label(
            subtitle,
            14.0,
            460.0,
            if issues == 0 { t.good } else { t.warning },
        ));
    let action = Button::new(if issues == 0 {
        "Reset demo"
    } else {
        "Run checks"
    })
    .variant(ButtonVariant::Contrast)
    .on_press(|s: &mut State| s.recovered = !s.recovered)
    .build(&t.kit)
    .key("run");
    row()
        .w_full()
        .center_y()
        .justify_between()
        .gap(8.0)
        .child(copy)
        .child(action)
}

fn service_row(t: &Theme, service: &Service, compact: bool) -> El {
    let name = col()
        .gap(3.0)
        .grow(1.0)
        .shrink()
        .child(label(service.name, 15.0, 560.0, t.ink).truncate())
        .child(label(
            format!("localhost:{}", service.port),
            12.0,
            430.0,
            t.muted,
        ));
    let latency = service
        .latest()
        .map_or_else(|| "—".to_owned(), |ms| format!("{ms} ms"));
    let mut line = row()
        .key(service.id)
        .h(64.0)
        .center_y()
        .gap(if compact { 8.0 } else { 24.0 })
        .px(if compact { 12.0 } else { 20.0 })
        .child(name);
    if !compact {
        line = line.child(latency_history(t, &service.samples));
    }
    line.child(
        text(latency)
            .w(58.0)
            .font(TextStyle::new(13.0, 500.0).features("'tnum' 1"))
            .color(t.muted),
    )
    .child(row().w(100.0).child(status(t, service.health())))
}
