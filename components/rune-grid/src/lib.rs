#![forbid(unsafe_code)]
//! A schema-driven Rune grid. The host owns network I/O and receives commands via snapshots.
use design::{Appearance, Density};
use kit::{SortDir, TableState};
use protocol::*;
use rune::{Runtime, Tx};
pub use rune_extras::{Bind, Grid, GridLayout, GridRange, design, kit, rune, shortcuts};
pub use rune_grid_protocol as protocol;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use shortcuts::{Shortcuts, Spec};
use std::collections::{BTreeMap, BTreeSet};
mod inspection;
mod view;
pub use view::view;

const VIEWPORT: &str = "records/viewport-scroll-area/viewport";
const COMMANDS: &[Spec] = &[
    Spec::new("grid.find", "Find and filter", "mod+f"),
    Spec::new("grid.sort", "Multi-column sort", "mod+shift+s"),
    Spec::new("grid.clear", "Clear query", "mod+shift+f"),
    Spec::new("grid.edit", "Edit selected rows", "f2"),
    Spec::new("grid.jump", "Go to row", "mod+g"),
    Spec::new("grid.export", "Export all matches", "mod+shift+e"),
    Spec::new("grid.primary", "App action", "mod+enter"),
    Spec::new("grid.layout", "Column layout", "mod+shift+c"),
    Spec::new("grid.group", "Group and subtotal", "mod+shift+g"),
    Spec::new("grid.views", "Saved views", ""),
    Spec::new("grid.history", "Change history", ""),
    Spec::new("grid.refresh", "Refresh records", ""),
    Spec::new("grid.apps", "Switch app", ""),
    Spec::new("grid.logout", "Sign out", ""),
];
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub order: Vec<String>,
    pub widths: BTreeMap<String, f32>,
    pub hidden: Vec<String>,
    pub pins: usize,
    pub dark: bool,
    pub roomy: bool,
    pub hide_highlights: bool,
    pub keys: String,
    #[cfg(feature = "dashboard")]
    pub dashboard: rune_dashboard::Layout,
}
#[derive(Deserialize)]
pub struct Start {
    pub schema: Schema,
    pub query: Query,
    pub page: Page,
    pub layout: Layout,
    pub can_edit: bool,
    pub identity: String,
}
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Update {
    pub page: Option<Page>,
    pub query: Option<Query>,
    pub layout: Option<Layout>,
    pub jump: Option<usize>,
    pub clear: bool,
    pub status: Option<String>,
    pub streaming: Option<bool>,
    pub connected: Option<bool>,
    pub busy: Option<bool>,
    pub writing: Option<bool>,
    pub exporting: Option<bool>,
    pub trend: Option<Vec<i64>>,
    #[cfg(feature = "dashboard")]
    pub charts: Option<rune_dashboard::Data>,
}
pub struct VirtualGrid {
    pub schema: Schema,
    pub query: Query,
    pub summary: Summary,
    page: Page,
    table: TableState,
    keys: Shortcuts,
    look: Appearance,
    pins: usize,
    hide_highlights: bool,
    can_edit: bool,
    identity: String,
    status: String,
    connected: bool,
    streaming: bool,
    busy: bool,
    writing: bool,
    exporting: bool,
    trend: Vec<i64>,
    selected: BTreeMap<String, Record>,
    serial: u32,
    intent: Value,
    on_intent: Option<fn(&Value)>,
    history: Option<inspection::History>,
    #[cfg(feature = "dashboard")]
    board: rune_dashboard::Dashboard,
}
// The inner scroll area uses local coordinates. Request a new block only
// near an edge so reversing direction doesn't thrash the same two blocks.
fn location(start: usize, local: usize, total: usize) -> (usize, usize) {
    let top = start.saturating_add(local).min(total.saturating_sub(1));
    let want = if (STEP / 2..STEP * 2).contains(&local) {
        start
    } else {
        window_start(top, total)
    };
    (top, want)
}
impl VirtualGrid {
    pub fn new(mut init: Start) -> Result<Self, String> {
        init.schema.validate(&init.query)?;
        if init.schema.fields.is_empty() || init.schema.field(&init.schema.metric).is_none() {
            return Err("Missing columns or total field".into());
        }
        let summary = init.page.summary.take().ok_or("Missing initial total")?;
        Self::check_page(&init.page, &init.schema, summary.count)?;
        let mut grid = Self {
            schema: init.schema,
            query: init.query,
            summary,
            page: init.page,
            table: TableState::new().key("records"),
            #[cfg(not(feature = "dashboard"))]
            keys: Shortcuts::new(&[COMMANDS], &[])?,
            #[cfg(feature = "dashboard")]
            board: Default::default(),
            #[cfg(feature = "dashboard")]
            keys: Shortcuts::new(&[COMMANDS, rune_dashboard::COMMANDS], &[])?,
            look: Appearance::default(),
            pins: 0,
            hide_highlights: false,
            can_edit: init.can_edit,
            identity: init.identity,
            status: String::new(),
            connected: false,
            streaming: false,
            busy: false,
            writing: false,
            exporting: false,
            trend: vec![],
            selected: BTreeMap::new(),
            serial: 0,
            intent: Value::Null,
            on_intent: None,
            history: None,
        };
        grid.restore(init.layout)?;
        grid.sync_sort();
        Ok(grid)
    }
    fn check_page(page: &Page, schema: &Schema, total: usize) -> Result<(), String> {
        let mut ids = BTreeSet::new();
        if page.rows.len() > WINDOW
            || (!page.rows.is_empty() && page.offset.saturating_add(page.rows.len()) > total)
            || page.rows.iter().any(|r| {
                r.values.len() != schema.fields.len() || r.id.is_empty() || !ids.insert(&r.id)
            })
        {
            return Err("Inconsistent record window".into());
        }
        Ok(())
    }
    fn sync_sort(&mut self) {
        if let Some(sort) = self.query.sort.first() {
            self.table.set_sort(
                &sort.key,
                if sort.desc {
                    SortDir::Descending
                } else {
                    SortDir::Ascending
                },
            )
        } else {
            self.table.clear_sort()
        }
    }
    pub fn row(&self, index: usize) -> Option<&Record> {
        self.page.rows.get(index.checked_sub(self.page.offset)?)
    }
    pub fn layout(&self) -> Layout {
        let columns = &self.schema.fields;
        Layout {
            order: self.table.column_order().to_vec(),
            widths: columns
                .iter()
                .filter_map(|f| self.table.column_width(&f.key).map(|w| (f.key.clone(), w)))
                .collect(),
            hidden: columns
                .iter()
                .filter(|f| self.table.is_column_hidden(&f.key))
                .map(|f| f.key.clone())
                .collect(),
            pins: self.pins,
            hide_highlights: self.hide_highlights,
            dark: self.look.dark,
            roomy: self.look.density == Density::Comfortable,
            keys: self.keys.export(),
            #[cfg(feature = "dashboard")]
            dashboard: self.board.layout.clone(),
        }
    }
    pub fn restore(&mut self, p: Layout) -> Result<(), String> {
        let fields = &self.schema.fields;
        if p.order
            .iter()
            .chain(&p.hidden)
            .any(|id| self.schema.field(id).is_none())
            || p.order.iter().collect::<BTreeSet<_>>().len() != p.order.len()
            || p.widths.iter().any(|(id, w)| {
                self.schema.field(id).is_none() || !w.is_finite() || !(60.0..=2000.0).contains(w)
            })
            || fields.iter().all(|f| p.hidden.contains(&f.key))
        {
            return Err("Invalid column layout".into());
        }
        if !p.keys.is_empty() {
            self.keys.import(&p.keys)?;
        }
        #[cfg(feature = "dashboard")]
        self.board.restore(p.dashboard);
        self.hide_highlights = p.hide_highlights;
        self.pins = p.pins.min(fields.len().saturating_sub(1));
        self.look = Appearance {
            dark: p.dark,
            density: if p.roomy {
                Density::Comfortable
            } else {
                Density::Compact
            },
        };
        self.table.set_column_order(p.order);
        for field in fields {
            self.table
                .set_column_hidden(&field.key, p.hidden.contains(&field.key));
            self.table.reset_column_width(&field.key);
            if let Some(w) = p.widths.get(&field.key) {
                self.table.set_column_width(&field.key, *w);
            }
        }
        Ok(())
    }
    pub fn apply(&mut self, mut update: Update, tx: &mut Tx) -> Result<(), String> {
        let before = self.summary_state();
        tx.instant();
        if let Some(layout) = update.layout {
            self.restore(layout)?;
        }
        if let Some(q) = update.query {
            self.schema.validate(&q)?;
            self.query = q;
            self.sync_sort();
        }
        if let Some(mut page) = update.page.take() {
            let count = page.summary.as_ref().unwrap_or(&self.summary).count;
            Self::check_page(&page, &self.schema, count)?;
            if let Some(summary) = page.summary.take() {
                self.summary = summary;
            }
            self.page = page;
        }
        if update.clear {
            self.selected.clear();
            self.table.clear_selection();
        }
        if let Some(v) = update.busy {
            self.busy = v
        }
        if let Some(v) = update.writing {
            self.writing = v
        }
        if let Some(v) = update.exporting {
            self.exporting = v
        }
        if let Some(v) = update.connected {
            self.connected = v
        }
        if let Some(v) = update.streaming {
            self.streaming = v
        }
        if let Some(v) = update.status {
            self.status = v
        }
        if let Some(v) = update.trend {
            self.trend = v
        }
        #[cfg(feature = "dashboard")]
        if let Some(data) = update.charts
            && data.revision == self.page.revision
        {
            self.board.replace(data);
        }
        if let Some(index) = update.jump {
            tx.scroll_to_y_f64(
                VIEWPORT,
                index.saturating_sub(self.page.offset) as f64 * self.look.density.row() as f64,
            );
        }
        self.record("host", "update", before);
        Ok(())
    }
    #[cfg(feature = "dashboard")]
    fn chart_action(&mut self, action: rune_dashboard::Action) {
        self.chart_from(action, "chart");
    }
    #[cfg(feature = "dashboard")]
    fn chart_from(&mut self, action: rune_dashboard::Action, source: &'static str) {
        let before = self.summary_state();
        if let Some(intent) = self.board.handle(action) {
            self.issue("chart", intent, source)
        }
        self.record(source, "dashboard", before);
    }
    /// Deliver actions even if a click or shortcut leaves the rendered frame unchanged.
    /// Hosts should queue their work until the current Rune event has returned.
    pub fn on_intent(&mut self, listener: fn(&Value)) {
        self.on_intent = Some(listener);
    }
    fn issue(&mut self, id: &'static str, data: Value, source: &'static str) {
        if self.disabled_reason(id).is_some() {
            return;
        }
        self.serial += 1;
        self.record_request(source, id);
        self.intent = json!({"serial":self.serial,"id":id,"data":data});
        if let Some(send) = self.on_intent {
            send(&self.intent);
        }
    }
    fn toggle_id(&mut self, id: &str) {
        let before = self.summary_state();
        if self.selected.remove(id).is_none() {
            if self.selected.len() >= MAX_BATCH {
                self.status = "Select up to 100 rows".into();
                return;
            }
            if let Some(record) = self.page.rows.iter().find(|r| r.id == id).cloned() {
                self.selected.insert(record.id.clone(), record);
            }
        }
        self.record("button", "selection", before);
    }
    #[cfg(test)]
    fn toggle(&mut self, record: Record) {
        let before = self.summary_state();
        if self.selected.remove(&record.id).is_none() {
            if self.selected.len() >= MAX_BATCH {
                self.status = "Select up to 100 rows".into();
                return;
            }
            self.toggle_id(&record.id);
            return;
        }
        self.record("button", "selection", before);
    }
    fn deselect(&mut self) {
        let before = self.summary_state();
        self.selected.clear();
        self.record("button", "selection", before);
    }
    fn open_row(&mut self, id: &str) {
        if self.disabled_reason("open-row").is_some() {
            return;
        }
        if let Some(row) = self.page.rows.iter().find(|r| r.id == id).cloned() {
            let before = self.summary_state();
            self.selected.clear();
            self.selected.insert(row.id.clone(), row);
            self.record("row", "selection", before);
            self.issue("edit", Value::Null, "row");
        }
    }
    pub fn snapshot(rt: &Runtime<Self>) -> Value {
        let s = &rt.state;
        let y = rt.scroll_offset_f64(VIEWPORT).unwrap_or_default().1.max(0.);
        let local = (y / s.look.density.row() as f64) as usize;
        let (top, offset) = location(s.page.offset, local, s.summary.count);
        #[cfg(feature = "dashboard")]
        let board = s.board.state();
        #[cfg(not(feature = "dashboard"))]
        let board = Value::Null;
        json!({"board":board,"top":top,"want":offset,"offset":s.page.offset,"count":s.summary.count,
            "sort":s.query.sort,"revision":s.page.revision,"first":s.row(top).map(|r|&r.id),"loaded":s.page.rows.len(),"layout":s.layout(),
            "selection":s.selected.values().collect::<Vec<_>>(),"intent":s.intent,
            "busy":s.busy,"overlay":s.keys.settings_open()||s.keys.commands_open()})
    }
    pub fn notice(&mut self, msg: String) {
        self.status = msg;
    }
}

#[cfg(test)]
mod tests;
