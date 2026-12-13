#![forbid(unsafe_code)]
use rune::Latest;
use rune_kit_core::{SortDir, Table, TableColumn, TableState, TableStyle};
use rune_workbench::*;
use workbench_core::database::{self, DEFAULT_SQL, Results, SUMMARY, Value};

const APP: &[Spec] = &[
    Spec::new("sql.run", "Run SQL", "mod+enter").in_field(),
    Spec::new("sql.open", "Open database", "mod+o").in_field(),
    Spec::new("sql.summary", "Summarize by city", "mod+shift+s"),
    Spec::new("sql.cancel", "Cancel query", "mod+shift+x").in_field(),
];
struct State {
    keys: Shortcuts,
    look: Appearance,
    path: TextEdit,
    sql: TextEdit,
    table: TableState,
    data: Results,
    order: Vec<usize>,
    latest: Latest<Result<Results, String>>,
    loading: bool,
    error: String,
    source: String,
}
fn table_state() -> TableState {
    TableState::new().key("results").multi_select(true)
}
impl Default for State {
    fn default() -> Self {
        let mut s = Self {
            keys: Shortcuts::new(&[WINDOW, APP], &[]).expect("default bindings"),
            look: Appearance::default(),
            path: TextEdit::default(),
            sql: TextEdit::new(DEFAULT_SQL),
            table: table_state(),
            data: Results::default(),
            order: vec![],
            latest: Latest::default(),
            loading: false,
            error: String::new(),
            source: String::new(),
        };
        s.seed(DEFAULT_SQL);
        s
    }
}
impl State {
    fn seed(&mut self, sql: &str) {
        self.sql = TextEdit::new(sql);
        self.accept(database::run("", sql));
    }
    fn submit(&mut self) {
        let path = self.path.text.trim().to_owned();
        let sql = self.sql.text.clone();
        self.source = path.clone();
        self.error.clear();
        self.loading = true;
        self.latest
            .request((path, sql), |(path, sql)| database::run(&path, &sql));
    }
    fn connect(&mut self) {
        self.sql = TextEdit::new(
            "SELECT name, type, sql FROM sqlite_schema WHERE type IN ('table','view')",
        );
        self.submit();
    }
    fn cancel(&mut self) {
        self.latest.cancel();
        self.accept(Err("Request cancelled".into()));
    }
    fn preset(&mut self, sql: &str) {
        self.path = TextEdit::default();
        self.sql = TextEdit::new(sql);
        self.submit();
    }
    fn accept(&mut self, result: Result<Results, String>) {
        self.loading = false;
        self.table = table_state();
        self.order.clear();
        match result {
            Ok(data) => {
                self.error.clear();
                self.order.extend(0..data.rows.len());
                self.data = data;
            }
            Err(e) => {
                self.error = e;
                self.data = Results::default();
            }
        }
    }
    fn collect(&mut self) -> bool {
        if let Some(data) = self.latest.take() {
            self.accept(data);
            true
        } else {
            false
        }
    }
    fn sort(&mut self, id: &str, dir: SortDir) {
        let Ok(col) = id.parse::<usize>() else { return };
        self.order.sort_unstable_by(|&a, &b| {
            let cmp = self.data.rows[a][col].compare(&self.data.rows[b][col]);
            (if dir == SortDir::Descending {
                cmp.reverse()
            } else {
                cmp
            })
            .then(a.cmp(&b))
        });
    }
}
fn results(s: &State, d: &Design) -> El {
    let k = &d.kit;
    if s.loading || !s.error.is_empty() || s.order.is_empty() {
        let text = if s.loading {
            "Reading rows…"
        } else if s.error.is_empty() {
            "No matching rows"
        } else {
            "Query failed"
        };
        let mut msg = d.stack().center().child(d.heading(text));
        if s.loading {
            msg = msg.child(action(d, "cancel", "Cancel", false, |s: &mut State| {
                s.cancel();
            }));
        } else {
            if !s.error.is_empty() {
                msg = msg.child(d.words(&s.error, Type::Body, Tone::Error).key("error"));
            }
            msg = msg.child(action(
                d,
                "recover",
                "Load example",
                false,
                |s: &mut State| s.preset(DEFAULT_SQL),
            ));
        }
        return msg;
    }
    let mut table = Table::new(
        |s: &State| &s.table,
        |s: &mut State| &mut s.table,
        |s: &State| s.order.len(),
        |s: &State, i| format!("result-{}", s.order[i]).into(),
    )
    .name("Query results")
    .scroll_wide(true)
    .scroll_bar(true)
    .virtual_columns(true)
    .zebra(true)
    .style(TableStyle {
        row_height: d.density.row(),
        ..TableStyle::from_kit(k)
    })
    .on_sort(|s, id, dir, tx| {
        s.sort(id, dir);
        tx.scroll_to_y("results/viewport-scroll-area/viewport", 0.);
    })
    .cell(|s, i, id| {
        let v = &s.data.rows[s.order[i]][id.parse::<usize>().unwrap()];
        match v {
            Value::Null => Cell::text("NULL").muted(),
            Value::Text(_) => Cell::text(v.display()),
            _ => Cell::text(v.display()).mono(),
        }
    });
    for (i, title) in s.data.columns.iter().enumerate() {
        let number = matches!(s.data.rows[0][i], Value::Integer(_) | Value::Decimal(_));
        let column = TableColumn::new(i.to_string(), title.clone())
            .sortable()
            .min(if number { 98. } else { 146. })
            .flex(1.);
        table = table.column(if number {
            column.align(rune::Align::End)
        } else {
            column
        });
    }
    table.build(s, k).grow(1.).min_h(0.)
}
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let d = Design::new(s.look, Accent::Ocean, cx.window_size());
    let path = field(
        &d,
        "path",
        "SQLite file path or blank for sample",
        &s.path,
        |s: &mut State| &mut s.path,
    );
    let path_row =
        d.line()
            .child(path)
            .child(action(&d, "connect", "Open", false, |s: &mut State| {
                s.connect();
            }));
    let query = TextInput::new(&s.sql)
        .label("SQL query")
        .width(None)
        .large()
        .on_edit(|s: &mut State| &mut s.sql)
        .on_submit(|s: &mut State, _| s.submit())
        .build(&d.kit)
        .key("sql")
        .key_context("Typing")
        .min_w(0.)
        .shrink();
    let editor = d
        .card()
        .child(path_row)
        .child(
            d.line()
                .child(query)
                .child(action(&d, "run", "Run SQL", true, State::submit)),
        );
    let mut strip = d
        .line()
        .child(d.label("SAMPLES"))
        .child(action(&d, "sample", "Orders", false, |s: &mut State| {
            s.preset(DEFAULT_SQL)
        }))
        .child(action(&d, "summary", "By city", false, |s: &mut State| {
            s.preset(SUMMARY)
        }))
        .child(spacer())
        .child(d.status("Read only", Tone::Good));
    if !d.narrow {
        strip = strip.child(d.caption(s.keys.hint("sql.run", "Run")));
    }
    let count = if s.loading {
        "Working…".to_string()
    } else {
        format!(
            "{} rows{}    /    {} columns",
            s.order.len(),
            if s.data.capped { "  ·  limited" } else { "" },
            s.data.columns.len()
        )
    };
    let content = d
        .card()
        .grow(1.)
        .child(
            d.line()
                .child(d.heading("Results"))
                .child(spacer())
                .child(d.caption(count).key("row-count")),
        )
        .child(results(s, &d));
    let mut schemas = col().gap(5.).min_h(0.).grow(1.).scroll(Default::default());
    for (i, name) in s.data.tables.iter().enumerate() {
        let sql = database::browse(name);
        schemas = schemas.child(action(
            &d,
            &format!("browse-{i}"),
            name,
            false,
            move |s: &mut State| {
                s.path = TextEdit::new(&s.source);
                s.sql = TextEdit::new(&sql);
                s.submit();
            },
        ));
    }
    let schema = d
        .card()
        .w(195.)
        .child(d.label("TABLES & VIEWS"))
        .child(d.heading(if s.source.is_empty() {
            "Sample store"
        } else {
            "Local database"
        }))
        .child(schemas)
        .child(d.caption("Preview up to 10,000 rows"));
    let mut work = d.stack().child(strip).child(editor).child(content);
    if !d.narrow {
        work = row()
            .gap(d.gap)
            .grow(1.)
            .min_h(0.)
            .child(schema)
            .child(work);
    }
    let mut commands = Actions::new(bind!(keys));
    commands.on("sql.run", |s, _| s.submit());
    commands.on("sql.open", |s, _| s.connect());
    commands.on("sql.summary", |s, _| s.preset(SUMMARY));
    if s.loading {
        commands.on("sql.cancel", |s, _| s.cancel());
    }
    window(
        s,
        &d,
        bind!(look),
        commands,
        "SQLite explorer",
        "Local workspace   /   Preview queries and sort results",
        work,
    )
}
fn main() {
    rune::run(AppSpec {
        init: || {
            let mut s = State::default();
            if !rune::is_headless() {
                s.keys.use_local_profile("explorer");
            }
            s
        },
        setup: Some(|s: &mut State, w| s.latest.set_waker(w)),
        poll: Some(|s: &mut State, _, _| s.collect()),
        scenes: &[
            ("orders", |_| {}),
            ("summary", |s| {
                s.look.dark = true;
                s.seed(SUMMARY)
            }),
            ("error", |s| s.seed("SELECT missing_field FROM orders")),
            ("empty", |s| s.seed("SELECT id FROM orders WHERE 0")),
        ],
        ..spec("SQLite explorer", view)
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    use rune_workbench::check::*;
    fn wait(u: &mut rune::Runtime<State>) {
        let start = std::time::Instant::now();
        while u.state.loading {
            assert!(start.elapsed().as_secs() < 10);
            std::thread::sleep(std::time::Duration::from_millis(5));
            u.update(|s, _| {
                s.collect();
            });
            settle(u);
        }
    }
    #[test]
    fn browse_error_recovery_and_latest_wins() {
        let mut u = ui(State::default(), view, 1120.);
        assert!(u.state.data.capped);
        tap(&mut u, "browse-0");
        wait(&mut u);
        assert_eq!(u.state.order.len(), 6);
        fill(&mut u, "sql", "DROP TABLE orders");
        tap(&mut u, "run");
        wait(&mut u);
        assert!(u.find("error").is_some());
        tap(&mut u, "recover");
        tap(&mut u, "summary");
        wait(&mut u);
        assert_eq!(u.state.order.len(), 5);
        tap(&mut u, "header/1");
        let s = &u.state;
        assert!(
            s.order
                .windows(2)
                .all(|w| s.data.rows[w[0]][1].compare(&s.data.rows[w[1]][1]).is_le())
        );
    }
    #[test]
    fn cancel_does_not_publish_stale_results() {
        let mut u = ui(State::default(), view, 800.);
        tap(&mut u, "summary");
        tap(&mut u, "cancel");
        assert!(!u.state.loading && u.state.order.is_empty());
        tap(&mut u, "recover");
        wait(&mut u);
        assert!(u.state.data.capped);
    }
    #[test]
    fn compact() {
        sizes(view, &["run", "results", "connect"]);
    }
    #[test]
    fn keyboard_explorer() {
        let mut u = ui(State::default(), view, 1120.);
        press(&mut u, "mod+shift+s");
        wait(&mut u);
        assert_eq!(u.state.order.len(), 5);
        u.update(|_, tx| tx.focus("sql", true));
        settle(&mut u);
        press(&mut u, "mod+a");
        key(&mut u, Key::Text("SELECT 94".into()));
        press(&mut u, "mod+enter");
        wait(&mut u);
        assert_eq!(u.state.order.len(), 1);
    }
}
