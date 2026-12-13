use crate::{Bind, Data, SearchQuery, muted};
use rune::{Align, El, Key, TextEdit, Tx, col, row, spacer};
use rune_kit_core::{
    Button, ButtonVariant, Cell, Kit, SortDir, Table, TableColumn, TableState, TableStyle,
    TextInput,
};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct GridLayout {
    pub order: Vec<String>,
    pub hidden: Vec<String>,
    pub widths: Vec<(String, f32)>,
    pub sort: Option<(String, bool)>,
    pub pin_first: bool,
    #[serde(default)]
    pub search_options: GridSearchOptions,
}
mod search;
pub use search::{GridSearchOptions, GridText, highlight_matches};
mod window;
pub use window::GridRange;

struct Draft {
    row: String,
    column: String,
    value: TextEdit,
}
pub type CellRenderer<R> = fn(&R, &str, &Kit) -> Option<Cell>;
pub type TextStyler<R> = fn(&R, &str, &Kit) -> Option<GridText>;
pub struct Grid<R> {
    key: String,
    data: Data<R>,
    table: TableState,
    search: TextEdit,
    search_options: GridSearchOptions,
    search_menu: bool,
    highlights: SearchQuery,
    style: Option<TextStyler<R>>,
    draft: Option<Draft>,
    configuring: bool,
    pin: bool,
    pub message: String,
    window: Option<window::Window>,
    render: Option<CellRenderer<R>>,
}
impl<R: Clone + 'static> Grid<R> {
    pub fn new(key: &str, data: Data<R>) -> Self {
        Self {
            key: key.into(),
            data,
            table: TableState::new().key(key).multi_select(true),
            search: TextEdit::default(),
            search_options: GridSearchOptions::default(),
            search_menu: false,
            highlights: SearchQuery::default(),
            style: None,
            draft: None,
            configuring: false,
            pin: false,
            message: String::new(),
            window: None,
            render: None,
        }
    }
    fn copy_rows(&mut self, tx: &mut Tx) {
        let g = self;
        if let Some(range) = g.cell_range() {
            tx.copy(range.text);
            return;
        }
        let tsv = g.selected_tsv();
        if tsv.contains('\n') {
            tx.copy(tsv);
            g.message = "Copied visible selection".into();
        } else {
            g.message = "Selection hidden by search".into();
        }
    }
    fn toggle_columns(&mut self) {
        self.search_menu = false;
        self.configuring = !self.configuring;
    }
    fn edit_row(&mut self, id: &str, tx: &mut Tx) {
        if let Some(c) = self
            .data
            .columns()
            .iter()
            .find(|c| c.write.is_some() && !self.table.is_column_hidden(c.id))
        {
            self.begin_edit(id, c.id);
            tx.focus(format!("{}-editor", self.key), true);
        }
    }
    pub fn actions<S: 'static>(s: &S, a: &mut crate::shortcuts::Actions<S>, b: Bind<S, Self>) {
        let g = (b.get)(s);
        if g.draft.is_some() {
            return;
        }
        a.on("grid.search", move |s, tx| {
            tx.focus(format!("{}-search", (b.get)(s).key), true)
        });
        a.on("grid.toggle_columns", move |s, _| {
            (b.edit)(s).toggle_columns()
        });
        a.on("grid.clear_filters", move |s, tx| {
            let g = (b.edit)(s);
            g.search("");
            g.clear_filter();
            g.top(tx);
            tx.focus(format!("{}-search", g.key), true);
        });
        if !g.data.is_empty() {
            a.on("grid.select_all", move |s, tx| {
                // Let Kit select the virtualized rows. A logical command with no
                // physical modifiers reaches Table without matching the keymap again.
                if (b.get)(s).window.is_some() {
                    (b.edit)(s).deselect();
                }
                tx.focus(&(b.get)(s).key, true);
                tx.send_key(rune::KeyEvent {
                    key: Key::Command('a'),
                    mods: Default::default(),
                });
            });
        }
        if g.table.selected_len() > 0 {
            a.on("grid.copy", move |s, tx| (b.edit)(s).copy_rows(tx));
            if g.data
                .columns()
                .iter()
                .any(|c| c.write.is_some() && !g.table.is_column_hidden(c.id))
            {
                a.on("grid.edit", move |s, tx| {
                    let g = (b.edit)(s);
                    if let Some((i, col)) = g.window.as_ref().and_then(|w| w.active)
                        && !g.table.is_column_hidden(col)
                        && g.data.column(col).is_some_and(|c| c.write.is_some())
                    {
                        g.start_cell_edit(i, col, tx);
                        return;
                    }
                    if let Some(id) = g
                        .table
                        .cursor()
                        .filter(|id| g.table.is_selected(id))
                        .map(str::to_owned)
                        && (0..g.data.len()).any(|i| g.data.id(i) == id)
                    {
                        g.edit_row(&id, tx);
                    }
                });
            }
        }
    }
    pub fn with_text_style(mut self, style: TextStyler<R>) -> Self {
        self.style = Some(style);
        self
    }
    pub fn with_renderer(mut self, render: CellRenderer<R>) -> Self {
        self.render = Some(render);
        self
    }
    pub fn data(&self) -> &Data<R> {
        &self.data
    }
    pub fn insert(&mut self, record: R) -> Result<(), String> {
        self.data.insert(record)
    }
    pub fn refresh(&mut self, records: Vec<R>) -> Result<(), String> {
        if self.draft.is_some() {
            return Err("Save or cancel the active edit before refreshing".into());
        }
        self.data.refresh(records)
    }
    pub fn set_filter(&mut self, predicate: impl Fn(&R) -> bool + 'static) {
        self.data.set_filter(predicate);
    }
    pub fn clear_filter(&mut self) {
        self.data.clear_filter();
    }
    pub fn show_options(&mut self, show: bool) {
        self.search_menu = false;
        self.configuring = show;
    }
    pub fn selection(&self) -> impl Iterator<Item = &str> {
        self.table.selected()
    }
    pub fn search(&mut self, q: &str) {
        self.search = TextEdit::new(q);
        self.update_search();
    }
    pub fn sort(&mut self, id: &str, desc: bool) -> Result<(), String> {
        if self.table.is_column_hidden(id) {
            return Err("Show the column before sorting".into());
        }
        if self.data.column(id).is_none() {
            return Err("Unknown column".into());
        }
        if self.window.is_none() {
            self.data.sort(id, desc)?;
        }
        self.table.set_sort(
            id,
            if desc {
                SortDir::Descending
            } else {
                SortDir::Ascending
            },
        );
        Ok(())
    }
    fn columns(&self) -> Vec<TableColumn> {
        self.data
            .columns()
            .iter()
            .map(|c| {
                let col = TableColumn::new(c.id, c.title)
                    .min(if c.numeric { 92. } else { 112. })
                    .sortable();
                let col = if c.width > 0. {
                    col.width(c.width)
                } else {
                    col.flex(1.)
                };
                if c.numeric {
                    col.align(Align::End)
                } else {
                    col
                }
            })
            .collect()
    }
    pub fn layout(&self) -> GridLayout {
        let columns = self.data.columns();
        GridLayout {
            order: self.table.column_order().to_vec(),
            hidden: columns
                .iter()
                .filter(|c| self.table.is_column_hidden(c.id))
                .map(|c| c.id.into())
                .collect(),
            widths: columns
                .iter()
                .filter_map(|c| self.table.column_width(c.id).map(|w| (c.id.into(), w)))
                .collect(),
            sort: self
                .table
                .sort()
                .map(|(id, d)| (id.into(), d == SortDir::Descending)),
            pin_first: self.pin,
            search_options: self.search_options,
        }
    }
    /// Reject stale IDs and layouts with no visible columns before changing the grid.
    pub fn restore(&mut self, l: &GridLayout) -> Result<(), String> {
        let valid = |id: &String| self.data.column(id).is_some();
        if !l.order.iter().all(valid)
            || !l.hidden.iter().all(valid)
            || l.order
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len()
                != l.order.len()
            || self
                .data
                .columns()
                .iter()
                .all(|c| l.hidden.iter().any(|id| id == c.id))
            || l.widths
                .iter()
                .any(|(id, w)| !valid(id) || !w.is_finite() || !(1.0..=10000.0).contains(w))
            || l.sort
                .as_ref()
                .is_some_and(|(id, _)| !valid(id) || l.hidden.contains(id))
        {
            return Err("Layout does not match the grid schema".into());
        }
        self.draft = None;
        self.message.clear();
        self.pin = l.pin_first;
        self.set_search_options(l.search_options);
        self.table.set_column_order(l.order.clone());
        for c in self.data.columns() {
            self.table.show_column(c.id);
            self.table.reset_column_width(c.id);
        }
        for id in &l.hidden {
            self.table.hide_column(id);
        }
        for (id, w) in &l.widths {
            self.table.set_column_width(id, *w);
        }
        if let Some((id, desc)) = &l.sort {
            self.sort(id, *desc)?
        } else {
            self.table.clear_sort();
            self.data.reset_order();
        }
        Ok(())
    }
    pub fn selected_tsv(&self) -> String {
        let cols = self.table.visible_columns(&self.columns());
        self.data.tsv(
            &cols.iter().map(TableColumn::id).collect::<Vec<_>>(),
            |id| self.table.is_selected(id),
        )
    }
    pub fn begin_edit(&mut self, id: &str, column: &str) -> bool {
        let Some(c) = self.data.column(column) else {
            return false;
        };
        let Some(r) = self.data.get(id) else {
            return false;
        };
        if self.window.as_ref().is_some_and(|w| w.locked)
            || c.write.is_none()
            || self.table.is_column_hidden(column)
        {
            return false;
        }
        self.table.select(id);
        self.message.clear();
        self.draft = Some(Draft {
            row: id.into(),
            column: column.into(),
            value: TextEdit::new((c.value)(r)),
        });
        true
    }
    /// Submit the active editor. Retain the rejected input and error for correction.
    pub fn submit_edit(&mut self, value: &str) -> Result<(), String> {
        let draft = self.draft.as_mut().ok_or("No active editor")?;
        if let Err(e) = self.data.edit(&draft.row, &draft.column, value) {
            if draft.value.text != value {
                draft.value = TextEdit::new(value);
            }
            self.message = e.clone();
            return Err(e);
        }
        self.message = if let Some(w) = self.window.as_mut() {
            w.changed = Some(draft.row.clone());
            "Saving…".into()
        } else {
            "Saved".into()
        };
        self.draft = None;
        Ok(())
    }
    fn commit(&mut self, tx: &mut Tx) {
        if let Some(value) = self.draft.as_ref().map(|d| d.value.text.clone())
            && self.submit_edit(&value).is_ok()
        {
            tx.focus(&self.key, true);
        }
    }
    fn cancel(&mut self, tx: &mut Tx) {
        self.draft = None;
        self.message.clear();
        tx.focus(&self.key, true);
    }
    fn top(&self, tx: &mut Tx) {
        tx.scroll_to_y(format!("{}/viewport-scroll-area/viewport", self.key), 0.);
    }
    fn cell<S: 'static>(
        &self,
        b: Bind<S, Self>,
        k: &Kit,
        i: usize,
        id: &str,
        visible: Option<&[String]>,
    ) -> Cell {
        let Some(c) = self.data.column(id) else {
            return Cell::text("");
        };
        let key = self.data.id(i);
        if let Some(d) = &self.draft
            && d.row == key
            && d.column == id
        {
            return Cell::el(
                TextInput::new(&d.value)
                    .width(None)
                    .label(format!("Edit {} for {}", c.title, key))
                    .invalid(!self.message.is_empty())
                    .on_edit_opt(move |s: &mut S| (b.edit)(s).draft.as_mut().map(|d| &mut d.value))
                    .on_change(move |s: &mut S, _| (b.edit)(s).message.clear())
                    .on_key(move |s: &mut S, e, tx| {
                        if e.key == Key::Escape {
                            (b.edit)(s).cancel(tx);
                            true
                        } else {
                            false
                        }
                    })
                    .on_submit(move |s: &mut S, tx| (b.edit)(s).commit(tx))
                    .build(k)
                    .key(format!("{}-editor", self.key))
                    .key_context("Typing"),
            );
        }
        if let Some(ids) = visible {
            return self.window_cell(b, k, i, c, ids);
        }
        let record = self.data.row(i);
        if let Some(render) = self.render
            && let Some(cell) = render(record, id, k)
        {
            return cell;
        }
        let v = (c.value)(record);
        if c.write.is_some() {
            let row_id = key.to_owned();
            let col = c.id;
            let button = Button::new(if v.is_empty() {
                "Edit".to_owned()
            } else {
                v.clone()
            })
            .variant(ButtonVariant::Outline)
            .help(format!("Edit {} for {}", c.title, key))
            .on_press(move |s: &mut S, tx: &mut Tx| {
                let grid = (b.edit)(s);
                if grid.begin_edit(&row_id, col) {
                    tx.focus(format!("{}-editor", grid.key), true);
                }
            })
            .build(k)
            .label(format!("Edit {} for {key}, {v}", c.title))
            .key(format!("{}-edit-{key}-{col}", self.key));
            return Cell::el(if v.is_empty() {
                button
            } else {
                highlight_matches(button, &self.highlights, k)
            });
        }
        self.style
            .and_then(|style| style(record, id, k))
            .unwrap_or_else(|| GridText::new(k.c.text_base))
            .cell(v, c.numeric, &self.highlights, k)
    }
    fn options<S: 'static>(&self, b: Bind<S, Self>, k: &Kit) -> El {
        let shown = self.table.visible_columns(&self.columns()).len();
        let mut options = col()
            .gap(5.)
            .shrink()
            .min_h(0.)
            .max_h(316.)
            .padding(2.)
            .scroll(Default::default());
        for c in self.data.columns() {
            let id = c.id;
            let hidden = self.table.is_column_hidden(id);
            let sort = self.table.sort().filter(|(key, _)| *key == id);
            let desc = matches!(sort, Some((_, SortDir::Ascending)));
            options = options.child(
                row()
                    .center_y()
                    .gap(8.)
                    .child(
                        crate::label(c.title, k)
                            .grow(1.)
                            .shrink()
                            .min_w(0.)
                            .help_when_truncated(c.title)
                            .key(format!("{}-column-{id}", self.key)),
                    )
                    .child(
                        Button::new(if desc {
                            "Sort descending"
                        } else {
                            "Sort ascending"
                        })
                        .disabled(hidden)
                        .on_press(move |s: &mut S, tx: &mut Tx| {
                            let g = (b.edit)(s);
                            let _ = g.sort(id, desc);
                            g.top(tx);
                        })
                        .build(k)
                        .w(132.)
                        .label(format!(
                            "Sort {} {}",
                            c.title,
                            if desc { "descending" } else { "ascending" }
                        ))
                        .key(format!("{}-sort-{id}", self.key)),
                    )
                    .child(
                        Button::new(if hidden { "Show" } else { "Hide" })
                            .disabled(!hidden && shown == 1)
                            .on_press(move |s: &mut S| {
                                let g = (b.edit)(s);
                                g.table.set_column_hidden(id, !hidden);
                                if !hidden && g.table.sort().is_some_and(|(key, _)| key == id) {
                                    g.table.clear_sort();
                                    g.data.reset_order();
                                }
                            })
                            .build(k)
                            .w(58.)
                            .label(format!(
                                "{} {}",
                                if hidden { "Show" } else { "Hide" },
                                c.title
                            ))
                            .key(format!("{}-toggle-{id}", self.key)),
                    ),
            );
        }
        options
    }
    pub fn view<S: 'static>(s: &S, k: &Kit, b: Bind<S, Self>, name: &str, compact: bool) -> El {
        Self::with_density(s, k, b, name, compact, crate::design::Density::Comfortable)
    }
    pub fn with_density<S: 'static>(
        s: &S,
        k: &Kit,
        b: Bind<S, Self>,
        name: &str,
        compact: bool,
        density: crate::design::Density,
    ) -> El {
        let g = (b.get)(s);
        let key = &g.key;
        let mut body = col().gap(10.).grow(1.).min_h(0.);
        let mut buttons = row().gap(6.).center_y();
        if g.draft.is_some() {
            buttons = buttons
                .child(
                    Button::new("Save")
                        .variant(ButtonVariant::Contrast)
                        .on_press(move |s: &mut S, tx: &mut Tx| (b.edit)(s).commit(tx))
                        .build(k)
                        .key(format!("{key}-save")),
                )
                .child(
                    Button::new("Cancel")
                        .on_press(move |s: &mut S, tx: &mut Tx| (b.edit)(s).cancel(tx))
                        .build(k)
                        .key(format!("{key}-cancel")),
                );
            body = body.child(buttons);
        } else {
            let search = TextInput::new(&g.search)
                .leading_icon(k.glyph.search)
                .large()
                .width(None)
                .label(format!("Search {name}"))
                .placeholder(if g.search_options.multi_term {
                    "Search all columns"
                } else {
                    "Search for a phrase"
                })
                .trailing(g.search_button(b, k))
                .on_edit(move |s: &mut S| &mut (b.edit)(s).search)
                .on_change(move |s: &mut S, tx| {
                    let g = (b.edit)(s);
                    g.update_search();
                    g.message.clear();
                    g.top(tx);
                })
                .build(k)
                .key(format!("{key}-search"))
                .key_context("Typing")
                .shrink()
                .min_w(0.);
            buttons = buttons
                .child(
                    Button::new("Columns")
                        .pressed(g.configuring)
                        .on_press(move |s: &mut S| {
                            (b.edit)(s).toggle_columns();
                        })
                        .build(k)
                        .key(format!("{key}-columns")),
                )
                .child(
                    Button::new(if g.pin { "Unpin first" } else { "Pin first" })
                        .pressed(g.pin)
                        .on_press(move |s: &mut S| {
                            let g = (b.edit)(s);
                            g.pin = !g.pin;
                        })
                        .build(k)
                        .key(format!("{key}-pin")),
                )
                .child(
                    Button::new(if g.window.as_ref().is_some_and(|w| w.active.is_some()) {
                        "Copy cells"
                    } else {
                        "Copy rows"
                    })
                    .disabled(g.table.selected_len() == 0)
                    .on_press(move |s: &mut S, tx: &mut Tx| {
                        (b.edit)(s).copy_rows(tx);
                    })
                    .build(k)
                    .key(format!("{key}-copy")),
                );
            body = if compact {
                body.child(search).child(buttons)
            } else {
                body.child(row().center_y().gap(12.).child(search).child(buttons))
            };
        }
        let kit = k.clone();
        // Resolve column order once per view, instead of allocating it in every painted cell.
        let visible = g.window.as_ref().map(|_| g.visible_ids());
        let mut grid = Table::new(
            move |s: &S| &(b.get)(s).table,
            move |s: &mut S| &mut (b.edit)(s).table,
            move |s: &S| (b.get)(s).data.len(),
            move |s: &S, i| (b.get)(s).data.id(i).into(),
        )
        .name(name)
        .virtual_columns(true)
        .scroll_wide(true)
        .scroll_bar(true)
        .frozen_columns(usize::from(g.pin))
        .style(TableStyle {
            row_height: density.row(),
            header_height: 35.,
            ..TableStyle::from_kit(k)
        })
        .zebra(true)
        .cell(move |s, i, id| (b.get)(s).cell(b, &kit, i, id, visible.as_deref()))
        .on_sort(move |s, id, dir, tx| {
            let g = (b.edit)(s);
            let _ = g.sort(id, dir == SortDir::Descending);
            g.top(tx);
        })
        .on_reorder(|_, _, _, _| {})
        .on_open(move |s, id, tx| (b.edit)(s).edit_row(id, tx));
        for column in g.columns() {
            grid = grid.column(column);
        }
        body = if g.data.is_empty() {
            let mut empty = col().center().gap(12.).grow(1.).child(crate::label(
                if g.data.total() == 0 {
                    "No records"
                } else {
                    "No matching records"
                },
                k,
            ));
            if (g.window.is_some() || g.data.total() > 0) && !g.search.text.is_empty() {
                empty = empty.child(
                    Button::new("Clear search")
                        .on_press(move |s: &mut S, tx: &mut Tx| {
                            let g = (b.edit)(s);
                            g.search("");
                            tx.focus(format!("{}-search", g.key), true);
                        })
                        .build(k)
                        .key(format!("{key}-clear")),
                );
            }
            body.child(empty)
        } else {
            body.child(
                grid.build(s, k)
                    .key_context("NativeGrid")
                    .grow(1.)
                    .min_h(0.),
            )
        };
        let mut footer = row()
            .center_y()
            .gap(10.)
            .child(
                muted(
                    if g.window.is_some() {
                        g.window_caption()
                    } else {
                        format!(
                            "{} of {} rows   ·   {} selected",
                            g.data.len(),
                            g.data.total(),
                            g.table.selected_len()
                        )
                    },
                    k,
                )
                .shrink(),
            )
            .child(spacer());
        if g.table.selected_len() > 0 && g.draft.is_none() {
            footer = footer.child(
                Button::new("Deselect")
                    .on_press(move |s: &mut S| (b.edit)(s).deselect())
                    .build(k)
                    .key(format!("{key}-deselect")),
            );
        }
        if !g.message.is_empty() {
            body = body.child(
                crate::label(&g.message, k)
                    .color(if g.draft.is_some() {
                        k.c.danger.fg
                    } else {
                        k.c.success.fg
                    })
                    .key(format!("{key}-message")),
            );
        }
        let mut layer = Vec::new();
        if g.draft.is_none() {
            g.panels(b, k, &mut layer);
        }
        body.child(footer).children(layer)
    }
}
