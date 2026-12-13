//! A separate, read-only projection. The host snapshot contains records and is private.
use super::*;
use shortcuts::{Actions, CommandSource};
use std::collections::VecDeque;

#[derive(Default, serde::Serialize)]
pub(super) struct History {
    sequence: u64,
    events: VecDeque<Value>,
}

#[derive(PartialEq, serde::Serialize)]
pub(super) struct State {
    busy: bool,
    writing: bool,
    exporting: bool,
    selected: usize,
    loaded: usize,
    total: usize,
    offset: usize,
    revision: i64,
    #[cfg(feature = "dashboard")]
    dashboard: bool,
}

fn route(source: CommandSource) -> &'static str {
    match source {
        CommandSource::Binding => "binding",
        CommandSource::Palette => "palette",
    }
}

impl VirtualGrid {
    pub(super) fn disabled_reason(&self, id: &str) -> Option<&'static str> {
        match id {
            "apps" | "logout" | "chart" => None,
            "export" => self.exporting.then_some("Export in progress"),
            _ if self.writing => Some("Save in progress"),
            "edit" | "open-row" | "history" if !self.can_edit => Some("Read-only access"),
            "edit" | "open-row" | "refresh" if self.busy => Some("Request in progress"),
            // Opening a row supplies its own selection.
            "edit" if self.selected.is_empty() => Some("Select a row"),
            "primary"
                if !self.can_edit
                    && matches!(
                        self.schema.id.as_str(),
                        "inventory" | "ledger" | "portfolio" | "operations"
                    ) =>
            {
                Some("Read-only access")
            }
            _ => None,
        }
    }

    pub(super) fn actions(&self) -> Actions<Self> {
        let mut actions = Actions::new(Bind::new(|s: &Self| &s.keys, |s| &mut s.keys));
        for spec in COMMANDS {
            let id = spec.id.strip_prefix("grid.").unwrap();
            actions.register(spec.id, self.disabled_reason(id), move |s, _, source| {
                s.issue(id, Value::Null, route(source));
            });
        }
        #[cfg(feature = "dashboard")]
        for spec in rune_dashboard::COMMANDS {
            let id = spec.id.strip_prefix("chart.").unwrap();
            let blocked =
                (!self.board.layout.visible && id != "toggle").then_some("Dashboard is hidden");
            actions.register(spec.id, blocked, move |s, _, source| {
                if s.board.layout.visible || id == "toggle" {
                    s.chart_from(
                        rune_dashboard::Action::Command(s.board.active, id),
                        route(source),
                    );
                }
            });
        }
        actions
    }

    pub(super) fn summary_state(&self) -> State {
        State {
            busy: self.busy || self.writing,
            writing: self.writing,
            exporting: self.exporting,
            selected: self.selected.len(),
            loaded: self.page.rows.len(),
            total: self.summary.count,
            offset: self.page.offset,
            revision: self.page.revision,
            #[cfg(feature = "dashboard")]
            dashboard: self.board.layout.visible,
        }
    }

    /// Record the last 32 requests and aggregate changes in memory. Turning it off
    /// drops the history immediately. No record keys, field values or payloads.
    pub fn observe(&mut self, enabled: bool) {
        if enabled {
            self.history.get_or_insert_with(History::default);
        } else {
            self.history = None;
        }
    }

    pub(super) fn record(&mut self, source: &str, reason: &str, before: State) {
        if self.history.is_some() {
            let after = self.summary_state();
            if after != before {
                self.push(json!({"kind":"change","source":source,"reason":reason,
                    "before":before,"after":after}));
            }
        }
    }

    pub(super) fn record_request(&mut self, source: &str, id: &str) {
        if self.history.is_some() {
            self.push(json!({"kind":"request","source":source,"command":id,"serial":self.serial}));
        }
    }

    fn push(&mut self, mut event: Value) {
        if let Some(history) = &mut self.history {
            history.sequence += 1;
            event["sequence"] = json!(history.sequence);
            if history.events.len() == 32 {
                history.events.pop_front();
            }
            history.events.push_back(event);
        }
    }

    /// Current registered page commands and optional diagnostic history.
    /// Read this on demand, separately from the per-frame host snapshot.
    pub fn inspect(&self) -> Value {
        let panel = if self.keys.settings_open() {
            "settings"
        } else if self.keys.commands_open() {
            "commands"
        } else {
            "grid"
        };
        json!({"component":"grid","panel":panel,"state":self.summary_state(),
            "commands":self.actions().inspect(self),"history":self.history})
    }
}
