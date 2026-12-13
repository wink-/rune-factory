use super::{PAGES, records::*};
use rune_extras::*;
use rune_kit_core::{DockEdge, GraphNode, NodeGraphState, PortEndpoint, PortSpec, PortTone};

const fn navigation() -> [shortcuts::Spec; 13] {
    let mut items = [shortcuts::Spec::new("", "", ""); 13];
    let keys = [
        "mod+1", "mod+2", "mod+3", "mod+4", "mod+5", "mod+6", "mod+7", "mod+k", "mod+8", "mod+9",
        "", "", "",
    ];
    let mut i = 0;
    while i < PAGES.len() {
        let title = if i == 7 { "Find a view" } else { PAGES[i].1 };
        items[i] = shortcuts::Spec::new(PAGES[i].0, title, keys[i]).in_field();
        i += 1;
    }
    items
}
pub struct State {
    pub keys: shortcuts::Shortcuts,
    pub page: usize,
    pub previous: usize,
    pub dark: bool,
    pub notice: String,
    pub services: Grid<Service>,
    pub sample: usize,
    pub ledger: Grid<Entry>,
    pub stock: Grid<Stock>,
    pub filter: QueryBuilder,
    pub props: Form,
    pub team: TreeGrid,
    pub panels: Panels,
    pub palette: CommandPalette,
    pub order: Form,
    pub sheet: Spreadsheet,
    pub plan: Plan,
    pub graph: Workflow,
    pub trade_dates: DateRangePicker,
}

impl Default for State {
    fn default() -> Self {
        let filter = QueryBuilder::new(
            "filter",
            vec!["Health", "Region", "Latency", "Service"],
            Query::group(
                true,
                vec![
                    Query::rule("Health", Op::Equals, "Degraded"),
                    Query::group(
                        false,
                        vec![
                            Query::rule("Region", Op::Equals, "London"),
                            Query::rule("Region", Op::Equals, "Sydney"),
                        ],
                    ),
                ],
            ),
        );
        let props = Form::new(
            "props",
            vec![
                Field::text("name", "Display name", "Release dashboard", true),
                Field::number("period", "Refresh seconds", 30, 5, 600),
                Field::flag("active", "Auto refresh", true),
                Field::number("rows", "Row limit", 100, 1, 10000),
                Field::text("group", "Default group", "All services", true),
                Field::flag("dense", "Compact rows", false),
            ],
        )
        .unwrap();
        let order = FormBuilder::default()
            .field(Field::text("title", "Request title", "", true))
            .field(Field::text("team", "Assigned team", "Operations", true))
            .field(Field::number("units", "Units", 5, 1, 500))
            .field(Field::flag("notify", "Notify requester", true))
            .build("request")
            .unwrap();
        let mut panels = Panels::split("dock", "Outline", "Preview");
        panels.layout.dock_at_leaf(
            "Notes".to_owned(),
            &"Preview".into(),
            DockEdge::Bottom,
            0.38,
        );
        let panels = Panels::new("dock", panels.layout);
        let commands = PAGES
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != 7)
            .map(|(_, p)| Command {
                id: p.0,
                title: p.1,
                shortcut: "",
            })
            .collect();
        Self {
            keys: shortcuts::Shortcuts::new(&[&navigation()], shortcuts::COMPONENTS)
                .expect("default bindings"),
            page: 0,
            previous: 0,
            dark: true,
            notice: String::new(),
            services: services(1000),
            sample: 0,
            ledger: transactions(),
            stock: inventory(),
            filter,
            props,
            team: tree(),
            panels,
            palette: CommandPalette::new("commands", commands),
            order,
            sheet: sheet(),
            plan: plan(),
            graph: graph(),
            trade_dates: rune_showcase_demo::trade_log::picker(),
        }
    }
}
fn tree() -> TreeGrid {
    let leaf = |name: &str, role: &str, team: &str| Branch::new(name, &[name, role, team], vec![]);
    TreeGrid::new(
        "people",
        &["Organization", "Role", "Location"],
        vec![
            Branch::new(
                "design",
                &["Design", "3 people", "Studio A"],
                vec![
                    leaf("Mira Chen", "Design lead", "London"),
                    Branch::new(
                        "research",
                        &["Research", "2 people", "Remote"],
                        vec![
                            leaf("Sage Patel", "Researcher", "Austin"),
                            leaf("Val Silva", "Analyst", "Lisbon"),
                        ],
                    ),
                ],
            ),
            Branch::new(
                "platform",
                &["Platform", "3 people", "Studio B"],
                vec![
                    leaf("Kai Morgan", "Engineer", "Sydney"),
                    leaf("Ana Morales", "Team lead", "Paris"),
                    leaf("Emil Tan", "Engineer", "London"),
                ],
            ),
            Branch::new(
                "ops",
                &["Operations", "2 people", "Remote"],
                vec![
                    leaf("Lea Ito", "Coordinator", "Tokyo"),
                    leaf("Jules Lim", "Planner", "Seoul"),
                ],
            ),
        ],
    )
    .unwrap()
}
fn sheet() -> Spreadsheet {
    let mut rows = vec![
        ["Project", "Jan", "Feb", "Mar", "Apr", "May"]
            .map(String::from)
            .to_vec(),
    ];
    for (i, area) in [
        "Design",
        "Printing",
        "Packaging",
        "Freight",
        "Materials",
        "Storage",
        "Supplies",
        "Equipment",
        "Travel",
        "Hosting",
    ]
    .iter()
    .enumerate()
    {
        let mut row = vec![area.to_string()];
        row.extend((1..=5).map(|j| (100 + (j * 137 + i * 879) % 2450).to_string()));
        rows.push(row);
    }
    Spreadsheet::new("budget", Sheet::new(rows).unwrap())
}
fn plan() -> Plan {
    let tasks = [
        ("brief", "Brief", "Planning", 0, 4, None),
        ("design", "Layouts", "Design", 4, 7, Some("brief")),
        ("copy", "Copy", "Editorial", 5, 5, Some("brief")),
        ("proof", "Proof", "Production", 12, 4, Some("design")),
        ("release", "Launch", "Publishing", 16, 4, Some("proof")),
    ]
    .into_iter()
    .map(|(id, name, owner, start, days, after)| Task {
        id,
        name,
        owner,
        start,
        days,
        after,
    })
    .collect();
    Plan::new("schedule", tasks).unwrap()
}
fn graph() -> Workflow {
    let mut g = NodeGraphState::new().with_snap_grid(14.);
    for (name, pos, title, kind, tone) in [
        ("src", [-320., -53.], "Import", "Orders", PortTone::Info),
        (
            "check",
            [-92., -53.],
            "Validate",
            "Required fields",
            PortTone::Warning,
        ),
        (
            "dest",
            [136., -53.],
            "Publish",
            "Daily summary",
            PortTone::Success,
        ),
    ] {
        let mut node = GraphNode::new(name, title, pos)
            .subtitle(kind)
            .tone(tone)
            .size(182., 112.);
        if name != "src" {
            node = node.port(PortSpec::input("in", "In"));
        }
        if name != "dest" {
            node = node.port(PortSpec::output("out", "Out"));
        }
        g.add_node(node);
    }
    for (a, b) in [("src", "check"), ("check", "dest")] {
        g.connect(PortEndpoint::new(a, "out"), PortEndpoint::new(b, "in"))
            .unwrap();
    }
    Workflow::new("workflow", g)
}
impl State {
    pub fn go(&mut self, page: usize, tx: &mut rune::Tx) {
        if page == 7 {
            if self.page != 7 {
                self.previous = self.page;
            }
            self.palette.reset();
            tx.focus("commands-search", true);
        }
        self.notice.clear();
        self.page = page;
    }
    pub fn run(&mut self, id: &str, tx: &mut rune::Tx) {
        if let Some(index) = PAGES.iter().position(|p| p.0 == id) {
            self.go(index, tx);
        }
    }
    pub fn dismiss(&mut self, tx: &mut rune::Tx) {
        self.go(self.previous, tx);
    }
    pub fn matches(&self, r: &Service) -> bool {
        let latency = r.latency.to_string();
        self.filter.query().matches(|field| match field {
            "Health" => Some(r.status),
            "Region" => Some(r.region),
            "Latency" => Some(&latency),
            "Service" => Some(r.name),
            _ => None,
        })
    }
}
