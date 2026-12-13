#![forbid(unsafe_code)]
mod models;
mod prefs;
mod records;
#[cfg(test)]
mod tests;
mod view;
use models::State;
use rune::AppSpec;

const PAGES: [(&str, &str, &str); 13] = [
    (
        "services",
        "Service monitor",
        "Refresh simulated readings across five regions.",
    ),
    (
        "transactions",
        "Transactions",
        "Sort by amount or search the November ledger.",
    ),
    (
        "inventory",
        "Inventory",
        "Select a bin or quantity to edit it in place.",
    ),
    (
        "query",
        "Query builder",
        "Build a condition and watch the matching services change.",
    ),
    (
        "inspector",
        "Property inspector",
        "Find a property, change its value and apply the set.",
    ),
    (
        "tree",
        "Organization",
        "Expand teams with the arrows beside their names.",
    ),
    (
        "dock",
        "Dockable panels",
        "Drag a panel title to a new edge or resize a divider.",
    ),
    (
        "palette",
        "Command palette",
        "Find a view by name or type a few letters in order.",
    ),
    (
        "form",
        "Request form",
        "Submit a supply request after checking each field.",
    ),
    (
        "sheet",
        "Budget sheet",
        "Select a cell and edit above. Shift extends a range.",
    ),
    (
        "timeline",
        "Project schedule",
        "Each frame represents one day. Predecessors constrain edits.",
    ),
    (
        "graph",
        "Workflow editor",
        "Move steps, connect ports or select and delete a connection.",
    ),
    (
        "trade-log",
        "Trade log",
        "Filter six fictional fills by an inclusive date range.",
    ),
];
fn main() {
    rune::run(AppSpec::<State> {
        init: || {
            let mut s = State::default();
            if !rune::is_headless() {
                s.keys.use_local_profile("showcase");
            }
            s
        },
        scenes: &[
            ("services", |s| s.page = 0),
            ("services-light", |s| {
                s.page = 0;
                s.dark = false;
            }),
            ("transactions", |s| s.page = 1),
            ("transactions-light", |s| {
                s.page = 1;
                s.dark = false;
            }),
            ("inventory", |s| s.page = 2),
            ("inventory-light", |s| {
                s.page = 2;
                s.dark = false;
            }),
            ("query", |s| s.page = 3),
            ("query-light", |s| {
                s.page = 3;
                s.dark = false;
            }),
            ("inspector", |s| s.page = 4),
            ("inspector-light", |s| {
                s.page = 4;
                s.dark = false;
            }),
            ("tree", |s| s.page = 5),
            ("tree-light", |s| {
                s.page = 5;
                s.dark = false;
            }),
            ("dock", |s| s.page = 6),
            ("dock-light", |s| {
                s.page = 6;
                s.dark = false;
            }),
            ("palette", |s| s.page = 7),
            ("palette-light", |s| {
                s.page = 7;
                s.dark = false;
            }),
            ("form", |s| s.page = 8),
            ("form-light", |s| {
                s.page = 8;
                s.dark = false;
            }),
            ("sheet", |s| s.page = 9),
            ("sheet-light", |s| {
                s.page = 9;
                s.dark = false;
            }),
            ("timeline", |s| s.page = 10),
            ("timeline-light", |s| {
                s.page = 10;
                s.dark = false;
            }),
            ("graph", |s| s.page = 11),
            ("graph-light", |s| {
                s.page = 11;
                s.dark = false;
            }),
            ("trade-log", |s| {
                s.page = 12;
                s.trade_dates.open();
            }),
            ("trade-log-light", |s| {
                s.page = 12;
                s.trade_dates.open();
                s.dark = false;
            }),
            ("inventory-error", |s| {
                s.page = 2;
                s.stock.begin_edit("ST-001", "qty");
                s.stock.submit_edit("-4").unwrap_err();
            }),
            ("empty", |s| s.services.search("unknown service")),
            ("columns", |s| s.services.show_options(true)),
        ],
        ..AppSpec::new("Rune Extras", (1040., 690.), State::default, view::view)
    });
}
