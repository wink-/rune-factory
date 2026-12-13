//! Searchable import history with numeric sorting and selection by stable ID.
use super::datatable::{DataTable, Record};
use super::library::ROUTES;
use super::{State, caption, title};
use rune::{Align, Color, El, TextEdit, Tx, col, el, row};
use rune_kit_core::{
    Button, ButtonVariant, Cell, IconButton, IconButtonVariant, Kit, SegmentedControl, SortDir,
    TableColumn, TableStyle, TextInput,
};
use std::cmp::Ordering;

pub(super) const FILTERS: [&str; 4] = ["All", "Complete", "Review", "Failed"];
const VIEWPORT: &str = "imports/viewport-scroll-area/viewport";

pub struct Activity {
    pub imports: DataTable<Run>,
    search: TextEdit,
    filter: usize,
}

pub struct Run {
    id: String,
    source: &'static str,
    trail: &'static str,
    files: usize,
    status: &'static str,
}

impl Record for Run {
    fn id(&self) -> &str {
        &self.id
    }

    fn compare(&self, other: &Self, column: &str) -> Ordering {
        match column {
            "source" => self.source.cmp(other.source),
            "trail" => self.trail.cmp(other.trail),
            "files" => self.files.cmp(&other.files),
            "status" => self.status.cmp(other.status),
            _ => self.id.cmp(&other.id),
        }
    }
}

impl Default for Activity {
    fn default() -> Self {
        let runs = (0..1000)
            .map(|i| Run {
                id: format!("FN-{:04}", 1000 - i),
                source: [
                    "Camera import",
                    "Trail survey",
                    "Field sketch",
                    "Audio sync",
                ][i % 4],
                trail: ROUTES[(i * 3 + i / 8) % ROUTES.len()],
                files: 1 + (i * 37 + 7) % 91,
                status: match i % 13 {
                    1 | 6 | 9 => "Review",
                    4 => "Failed",
                    _ => "Complete",
                },
            })
            .collect();
        let mut imports = DataTable::new("imports", runs);
        imports.state.set_sort("id", SortDir::Descending);
        Self {
            imports,
            search: TextEdit::default(),
            filter: 0,
        }
    }
}

impl Activity {
    fn refresh(&mut self) {
        let query = self.search.text.trim().to_lowercase();
        let status = FILTERS[self.filter];
        self.imports.filter(|run| {
            (self.filter == 0 || run.status == status)
                && (query.is_empty()
                    || [run.id.as_str(), run.source, run.trail]
                        .iter()
                        .any(|field| field.to_lowercase().contains(&query)))
        });
    }

    fn refilter(&mut self, tx: &mut Tx) {
        self.refresh();
        tx.scroll_to_y(VIEWPORT, 0.0);
    }

    pub fn preview(&mut self, search: &str) {
        self.search = TextEdit::new(search);
        self.filter = 2;
        self.imports.state.set_sort("files", SortDir::Descending);
        self.refresh();
        let first = self.imports.rows().next().map(|run| run.id.clone());
        if let Some(id) = first {
            self.imports.state.select(id);
        }
    }
}

fn toolbar(s: &State, k: &Kit, compact: bool) -> El {
    let mut field = TextInput::new(&s.activity.search)
        .label("Search imports")
        .placeholder("Search by ID, source or trail")
        .leading_icon(k.glyph.search)
        .width(None)
        .large()
        .on_edit(|s: &mut State| &mut s.activity.search)
        .on_change(|s: &mut State, tx| s.activity.refilter(tx));
    if !s.activity.search.text.is_empty() {
        field = field.trailing(
            IconButton::new(k.glyph.clear)
                .variant(IconButtonVariant::Ghost)
                .label("Clear search")
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.activity.search = TextEdit::default();
                    s.activity.refilter(tx);
                    tx.focus("import-search", true);
                })
                .build(k)
                .key("clear-import-search"),
        );
    }
    let field = field.build(k).key("import-search");
    let filter = SegmentedControl::new(&FILTERS, Some(s.activity.filter))
        .label("Import status")
        .width(if compact { None } else { Some(320.0) })
        .on_pick(|s: &mut State, index, tx| {
            s.activity.filter = index;
            s.activity.refilter(tx);
        })
        .build(k)
        .key("status-filter");
    if compact {
        col().gap(10.0).child(field).child(filter)
    } else {
        row()
            .center_y()
            .gap(14.0)
            .child(field.shrink().min_w(0.0))
            .child(filter)
    }
}

fn status(label: &str, color: Color) -> Cell {
    Cell::el(
        row()
            .center_y()
            .gap(7.0)
            .child(el().size(6.0, 6.0).radius(3.0).fill(color).a11y_hidden())
            .child(caption(label, color)),
    )
}

fn grid(s: &State, k: &Kit, compact: bool) -> El {
    let (good, review, failed) = (k.c.bg_accent, k.c.warning.fg, k.c.danger.fg);
    let mut table = DataTable::grid(
        |s: &State| &s.activity.imports,
        |s| &mut s.activity.imports,
        move |run, col| match col {
            "source" => Cell::text(run.source),
            "trail" => Cell::text(run.trail),
            "files" => Cell::text(run.files.to_string()).mono(),
            "status" => status(
                run.status,
                match run.status {
                    "Review" => review,
                    "Failed" => failed,
                    _ => good,
                },
            ),
            _ => Cell::text(&run.id).mono().muted(),
        },
    )
    .name("Import history")
    .column(
        TableColumn::new("id", "Import")
            .width(if compact { 88.0 } else { 108.0 })
            .min(84.0)
            .sortable(),
    )
    .column(
        TableColumn::new("source", "Source")
            .flex(1.0)
            .min(112.0)
            .sortable(),
    );
    if !compact {
        table = table.column(
            TableColumn::new("trail", "Trail")
                .flex(1.0)
                .min(120.0)
                .sortable(),
        );
    }
    table
        .column(
            TableColumn::new("status", "Status")
                .width(if compact { 96.0 } else { 126.0 })
                .min(96.0)
                .sortable(),
        )
        .column(
            TableColumn::new("files", "Files")
                .width(if compact { 68.0 } else { 84.0 })
                .min(68.0)
                .align(Align::End)
                .sortable(),
        )
        .on_sort(|s: &mut State, _, _, tx| {
            s.activity.imports.sort();
            tx.scroll_to_y(VIEWPORT, 0.0);
        })
        .style(TableStyle {
            row_height: 36.0,
            header_height: 34.0,
            cell_pad: if compact { 7.0 } else { 12.0 },
            selected: k.c.bg_accent.alpha(0.16),
            ..TableStyle::from_kit(k)
        })
        .build(s, k)
        .grow(1.0)
        .min_h(0.0)
}

fn no_results(k: &Kit) -> El {
    col()
        .center()
        .gap(14.0)
        .grow(1.0)
        .min_h(0.0)
        .fill(k.c.bg_deep)
        .radius(10.0)
        .child(caption("No matching imports", k.c.text_strong).key("no-imports"))
        .child(
            Button::new("Clear filters")
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.activity.search = TextEdit::default();
                    s.activity.filter = 0;
                    s.activity.refilter(tx);
                    tx.focus("import-search", true);
                })
                .build(k)
                .key("clear-filters"),
        )
}

pub fn view(s: &State, k: &Kit, compact: bool) -> El {
    let imports = &s.activity.imports;
    let count = imports.rows().len();
    let total = imports.total();
    let summary = if count == total {
        format!("{} imports", grouped(total))
    } else {
        format!("{} of {}", grouped(count), grouped(total))
    };
    let selected = imports.state.selected_len();
    let mut body = col()
        .gap(14.0)
        .child(
            row()
                .center_y()
                .justify_between()
                .child(title("Import history", k))
                .child(caption(summary, k.c.text_weak).key("import-count")),
        )
        .child(toolbar(s, k, compact))
        .child(if count == 0 {
            no_results(k)
        } else {
            grid(s, k, compact)
        });
    if selected > 0 {
        let shown = if count == total {
            selected
        } else {
            imports
                .rows()
                .filter(|r| imports.state.is_selected(&r.id))
                .count()
        };
        let summary = if shown == selected {
            format!("{selected} selected")
        } else {
            format!("{selected} selected · {} hidden", selected - shown)
        };
        body = body.child(
            row()
                .center_y()
                .justify_between()
                .child(caption(summary, k.c.text_strong).key("selection-count"))
                .child(
                    Button::new("Clear selection")
                        .variant(ButtonVariant::Outline)
                        .on_press(|s: &mut State| s.activity.imports.state.clear_selection())
                        .build(k)
                        .key("clear-selection"),
                ),
        );
    }
    body
}

fn grouped(count: usize) -> String {
    let mut digits = count.to_string();
    for at in (1..digits.len()).rev().skip(2).step_by(3) {
        digits.insert(at, ',');
    }
    digits
}
