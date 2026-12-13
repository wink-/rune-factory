use super::*;
use design::{Accent, Design, Tone, Type};
use kit::{Button, ButtonVariant, Cell, Table, TableColumn, TableStyle};
use rune::{Align, Cx, El, el, row, spacer};
use rune_extras::{GridText, SearchQuery, highlight_matches};

fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}
pub fn display(field: &Field, v: &str) -> String {
    match field.kind {
        Kind::Money | Kind::Signed => match v.parse::<i64>() {
            Ok(n) => format!(
                "{}${}.{:02}",
                if n < 0 { "−" } else { "" },
                grouped(n.unsigned_abs() / 100),
                n.unsigned_abs() % 100
            ),
            Err(_) => v.into(),
        },
        Kind::Integer => v.parse().map(grouped).unwrap_or_else(|_| v.into()),
        Kind::Ratio => v
            .parse()
            .map(|n| format!("{}×", fixed(n)))
            .unwrap_or_else(|_| v.into()),
        Kind::Percent => match v.parse() {
            Ok(n) => format!("{}%", fixed(n)),
            Err(_) => v.into(),
        },
        _ => v.to_owned(),
    }
}
fn action(s: &VirtualGrid, d: &Design, id: &'static str, label: &str) -> El {
    Button::new(label.to_owned())
        .variant(if id == "primary" {
            ButtonVariant::Submit
        } else {
            ButtonVariant::Outline
        })
        .disabled(s.disabled_reason(id).is_some())
        .on_press(move |s: &mut VirtualGrid| s.issue(id, Value::Null, "button"))
        .build(&d.kit)
        .key(format!("action-{id}"))
}
fn cell(s: &VirtualGrid, k: &kit::Kit, index: usize, key: &str, marks: &SearchQuery) -> Cell {
    let Some(r) = s.page.rows.get(index) else {
        return Cell::text(if key == "id" { "Loading…" } else { "" });
    };
    let Some(j) = s.schema.fields.iter().position(|f| f.key == key) else {
        return Cell::text("");
    };
    let f = &s.schema.fields[j];
    #[cfg(feature = "dashboard")]
    if s.board.layout.visible
        && key == "cents"
        && s.schema.id == "portfolio"
        && let Some(samples) = s.board.data.sparks.get(&r.id)
    {
        let c = if samples.last() >= samples.first() {
            k.c.success.fg
        } else {
            k.c.danger.fg
        };
        let line = rune_dashboard::charts::sparkline(samples, c, 19.)
            .w(64.)
            .label(format!("{} recent prices", r.id));
        return Cell::el(
            row()
                .gap(9.)
                .center_y()
                .child(line)
                .child(highlight_matches(
                    rune::text(display(f, &r.values[j])).color(k.c.text_accent),
                    marks,
                    k,
                )),
        );
    }
    if key == "id" {
        let selected = s.selected.contains_key(&r.id);
        let item = r.clone();
        return Cell::el(highlight_matches(
            Button::new(r.id.clone())
                .variant(ButtonVariant::Ghost)
                .pressed(selected)
                .on_press(move |s: &mut VirtualGrid| s.toggle(item.clone()))
                .build(k)
                .key(format!("pick-{}", r.id))
                .label(format!(
                    "{} {}",
                    if selected { "Deselect" } else { "Select" },
                    r.id
                )),
            marks,
            k,
        ));
    }
    let raw = &r.values[j];
    let ink = match raw.as_str() {
        "Critical" | "Out of stock" | "Delayed" | "Lost" => k.c.danger.fg,
        "Degraded" | "Reorder" | "Investigating" | "Proposal" | "Open" => k.c.warning.fg,
        "Available" | "Delivered" | "Healthy" | "Cleared" | "Won" | "Resolved" => k.c.success.fg,
        _ if f.kind == Kind::Signed => {
            if raw.starts_with('-') {
                k.c.danger.fg
            } else {
                k.c.success.fg
            }
        }
        _ if f.editable && s.can_edit => k.c.text_accent,
        _ => k.c.text_base,
    };
    GridText::new(ink).cell(display(f, raw), f.numeric(), marks, k)
}
fn records(s: &VirtualGrid, d: &Design) -> El {
    let kit = d.kit.clone();
    let marks = if s.hide_highlights {
        SearchQuery::default()
    } else if s.query.phrase {
        SearchQuery::phrase(&s.query.search)
    } else {
        SearchQuery::all_terms(&s.query.search)
    };
    let mut table = Table::new(
        |s: &VirtualGrid| &s.table,
        |s: &mut VirtualGrid| &mut s.table,
        // Kit indexes every key. Expose just the resident window to the renderer.
        |s: &VirtualGrid| s.page.rows.len(),
        |s: &VirtualGrid, i| s.page.rows[i].id.as_str().into(),
    )
    .name(&s.schema.name)
    .scroll_wide(true)
    .scroll_bar(true)
    .virtual_columns(true)
    .style(TableStyle {
        row_height: d.density.row(),
        header_height: 36.,
        ..TableStyle::from_kit(&d.kit)
    })
    .frozen_columns(s.pins)
    .zebra(true)
    .cell(move |s, i, id| cell(s, &kit, i, id, &marks))
    .on_reorder(|_, _, _, _| {})
    .on_sort(|s, key, dir, _| {
        s.issue(
            "header",
            json!({"key":key,"desc":dir==SortDir::Descending}),
            "header",
        )
    })
    .on_open(|s, id, _| s.open_row(id));
    for f in &s.schema.fields {
        let title = if let Some(i) = s.query.sort.iter().position(|a| a.key == f.key)
            && s.query.sort.len() > 1
        {
            format!(
                "{} {}{}",
                f.title,
                i + 1,
                if s.query.sort[i].desc { "↓" } else { "↑" }
            )
        } else {
            f.title.clone()
        };
        let mut column = TableColumn::new(&f.key, title).sortable().min(80.);
        column = if f.key == "label" || f.key == "client" {
            column.flex(1.)
        } else {
            #[cfg(feature = "dashboard")]
            let extra = if s.board.layout.visible && s.schema.id == "portfolio" && f.key == "cents"
            {
                75.
            } else {
                0.
            };
            #[cfg(not(feature = "dashboard"))]
            let extra = 0.;
            column.width(f.width as f32 + extra)
        };
        if f.numeric() {
            column = column.align(Align::End);
        }
        table = table.column(column);
    }
    table.build(s, &d.kit).grow(1.).min_h(0.)
}
fn chart(s: &VirtualGrid, d: &Design) -> El {
    let mut bars = row().gap(3.).center_y().h(28.);
    let max = s.trend.iter().max().copied().unwrap_or(1).max(1) as f32;
    for v in &s.trend {
        bars = bars.child(
            el().size(6., (25. * (*v as f32 / max)).max(2.))
                .fill(d.kit.c.text_accent)
                .radius(2.),
        );
    }
    bars.label("Recent request volume")
}
pub fn view(s: &VirtualGrid, cx: &mut Cx<VirtualGrid>) -> El {
    let accent = match s.schema.id.as_str() {
        "inventory" => Accent::Ochre,
        "portfolio" => Accent::Pine,
        "crm" => Accent::Iris,
        "ledger" => Accent::Rose,
        _ => Accent::Ocean,
    };
    let d = Design::new(s.look, accent, cx.window_size());
    let actions = s.actions();
    let mut body = d.stack();
    let metric = s.schema.field(&s.schema.metric).unwrap();
    let mut summary = d
        .line()
        .child(d.words(
            if s.summary.count == 1 {
                "1 record".to_owned()
            } else {
                format!("{} records", grouped(s.summary.count as u64))
            },
            Type::Heading,
            Tone::Main,
        ))
        .child(d.caption(&metric.title))
        .child(d.words(
            display(metric, &s.summary.total.to_string()),
            Type::Heading,
            Tone::Accent,
        ));
    if !d.narrow {
        if s.schema.id == "operations" {
            summary = summary.child(chart(s, &d));
        }
        summary = summary
            .child(spacer())
            .child(d.caption(&s.identity))
            .child(d.status(
                if s.connected {
                    "Connected"
                } else {
                    "Connecting"
                },
                if s.connected {
                    Tone::Good
                } else {
                    Tone::Warning
                },
            ));
    }
    body = body.child(summary);
    #[cfg(feature = "dashboard")]
    if s.board.layout.visible {
        body = body.child(rune_dashboard::view(
            &s.board,
            &d,
            s.look.dark,
            VirtualGrid::chart_action,
        ))
    }
    let mut card = d.card().grow(1.);
    #[cfg(feature = "dashboard")]
    let tools = d.line();
    #[cfg(not(feature = "dashboard"))]
    let mut tools = d.line();
    let main = if s.streaming {
        "Pause feed"
    } else {
        &s.schema.action
    };
    #[cfg(feature = "dashboard")]
    let (mut tools, mut used) = (
        tools.child(
            Button::new("Charts")
                .pressed(s.board.layout.visible)
                .variant(ButtonVariant::Outline)
                .on_press(|s: &mut VirtualGrid| {
                    s.chart_action(rune_dashboard::Action::Command(s.board.active, "toggle"))
                })
                .build(&d.kit)
                .key("show-dashboard"),
        ),
        81.,
    );
    #[cfg(not(feature = "dashboard"))]
    let mut used = 0.;
    for (id, label) in [
        ("primary", main),
        ("find", "Filter"),
        ("sort", "Sort"),
        ("group", "Group"),
        ("layout", "Columns"),
        ("views", "Views"),
        ("jump", "Go to"),
        ("edit", "Edit"),
        ("export", "Export"),
        ("history", "History"),
        ("clear", "Clear"),
        ("refresh", "Refresh"),
    ] {
        let width = label.chars().count() as f32 * 7.5 + 36.;
        if used + width > d.width - 28. && used > 0. {
            card = card.child(tools);
            tools = d.line();
            used = 0.;
        }
        tools = tools.child(action(s, &d, id, label));
        used += width;
    }
    card = card.child(tools);
    if let Some(key) = &s.query.group {
        let mut strip = d.line().child(action(s, &d, "buckets", "Subtotals"));
        if let Some(label) = &s.query.expanded {
            strip = strip
                .child(action(s, &d, "collapse", "Collapse"))
                .child(d.label(label));
        } else {
            strip = strip.child(d.caption(format!(
                "{} groups by {}",
                s.summary.buckets.len(),
                s.schema.field(key).unwrap().title
            )));
        }
        card = card.child(strip);
    }
    let info = if s.writing {
        "Saving records…"
    } else if s.busy {
        "Loading records…"
    } else if s.status.is_empty() && !s.can_edit {
        "Read-only access"
    } else if s.status.is_empty() {
        "Select row IDs to edit in bulk. Double-click a row to edit it."
    } else {
        &s.status
    };
    card = card.child(d.caption(info).key("grid-notice"));
    card = if s.summary.count == 0 {
        card.child(
            rune::col()
                .grow(1.)
                .center()
                .child(d.heading("No matching records"))
                .child(action(s, &d, "clear", "Clear filters").key("empty-clear")),
        )
    } else {
        card.child(records(s, &d))
    };
    let mut footer = d
        .line()
        .child(d.label(format!("{} selected", s.selected.len())));
    if !s.selected.is_empty() {
        footer = footer.child(
            Button::new("Deselect")
                .variant(ButtonVariant::Outline)
                .on_press(|s: &mut VirtualGrid| s.deselect())
                .build(&d.kit)
                .key("deselect-rows"),
        );
    }
    footer = footer.child(spacer()).child(d.caption(format!(
        "Loaded {}–{} of {}",
        (s.page.offset + 1).min(s.summary.count),
        s.page.offset + s.page.rows.len(),
        grouped(s.summary.count as u64)
    )));
    let mut extra = d
        .line()
        .child(action(s, &d, "apps", "Apps"))
        .child(actions.button(s, &d.kit));
    if !d.narrow {
        extra = extra.child(action(s, &d, "logout", "Sign out"));
    } else {
        footer = footer.child(action(s, &d, "logout", "Sign out"));
    }
    body = body.child(card.child(footer));
    let frame = d.frame_with(
        Bind::new(|s: &VirtualGrid| &s.look, |s| &mut s.look),
        &s.schema.name,
        &s.schema.caption,
        body,
        Some(extra),
    );
    actions.wrap(s, &d.kit, frame)
}
