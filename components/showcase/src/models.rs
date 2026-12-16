use super::{PAGES, records::*};
use rune_extras::*;
use rune_kit_core::{DockEdge, GraphNode, NodeGraphState, PortEndpoint, PortSpec, PortTone};

const fn navigation() -> [shortcuts::Spec; 17] {
    let mut items = [shortcuts::Spec::new("", "", ""); 17];
    let keys = [
        "mod+1", "mod+2", "mod+3", "mod+4", "mod+5", "mod+6", "mod+7", "mod+k", "mod+8", "mod+9",
        "", "", "", "", "", "", "",
    ];
    let mut i = 0;
    while i < PAGES.len() {
        let title = if i == 7 { "Find a view" } else { PAGES[i].1 };
        items[i] = shortcuts::Spec::new(PAGES[i].0, title, keys[i]).in_field();
        i += 1;
    }
    items
}
pub struct ReleaseDraft {
    pub version: rune::TextEdit,
    pub channel: &'static str,
    pub tests_green: bool,
    pub docs_checked: bool,
    pub notes: rune::TextEdit,
}
impl Default for ReleaseDraft {
    fn default() -> Self {
        Self {
            version: rune::TextEdit::new("v0.4.0"),
            channel: "Stable",
            tests_green: true,
            docs_checked: true,
            notes: rune::TextEdit::new("Adds Kanban, TagPicker, Wizard, and TransferList."),
        }
    }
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
    pub kanban: Kanban,
    pub tags: TagPicker,
    pub wizard: Wizard,
    pub release: ReleaseDraft,
    pub transfer: TransferList,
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
            kanban: kanban(),
            tags: tags(),
            wizard: wizard(),
            release: ReleaseDraft::default(),
            transfer: transfer(),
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
fn kanban() -> Kanban {
    let lanes = vec![
        Lane::new("backlog", "Backlog"),
        Lane::new("progress", "In Progress").wip_limit(2),
        Lane::new("review", "Review").wip_limit(2),
        Lane::new("ready", "Ready"),
    ];
    let cards = vec![
        Card::new("rel-101", "Contrast audit", "backlog")
            .assignee("Mira Chen")
            .priority(Priority::High)
            .tags(["a11y", "ui"]),
        Card::new("rel-102", "Bundle size budget", "backlog")
            .assignee("Emil Tan")
            .priority(Priority::Normal)
            .tags(["perf"]),
        Card::new("rel-103", "Keyboard focus traps", "progress")
            .assignee("Ana Morales")
            .priority(Priority::Urgent)
            .tags(["a11y", "ui"]),
        Card::new("rel-104", "Streaming snapshots", "progress")
            .assignee("Kai Morgan")
            .priority(Priority::High)
            .tags(["perf", "api"]),
        Card::new("rel-105", "Component guide copy", "review")
            .assignee("Lea Ito")
            .priority(Priority::Low)
            .tags(["docs"]),
        Card::new("rel-106", "Pinned lockfile check", "ready")
            .assignee("Jules Lim")
            .priority(Priority::Normal)
            .tags(["api"]),
    ];
    Kanban::new("board", Board::new(lanes, cards).unwrap())
}
fn tags() -> TagPicker {
    let options = vec![
        TagOption::new("perf", "Performance")
            .detail("Latency and frame budgets")
            .tone(TagTone::Warning),
        TagOption::new("a11y", "Accessibility")
            .detail("Keyboard navigation and roles")
            .tone(TagTone::Success),
        TagOption::new("security", "Security")
            .detail("Permissions and isolation")
            .tone(TagTone::Danger),
        TagOption::new("desktop", "Desktop")
            .detail("Native GPU windowing")
            .tone(TagTone::Accent),
        TagOption::new("browser", "Browser")
            .detail("WebAssembly canvas runtime")
            .tone(TagTone::Accent),
        TagOption::new("breaking", "Breaking")
            .detail("Requires migration notes")
            .tone(TagTone::Danger),
        TagOption::new("docs", "Documentation")
            .detail("Guides and API examples")
            .tone(TagTone::Neutral),
        TagOption::new("layout", "Layout")
            .detail("Responsive breakpoints")
            .tone(TagTone::Neutral),
    ];
    let policy = TagPolicy {
        max_tags: Some(6),
        allow_custom: true,
        max_len: 28,
    };
    TagPicker::new(
        "labels",
        TokenSet::new(
            options,
            vec!["perf".into(), "a11y".into(), "desktop".into()],
            policy,
        )
        .unwrap(),
    )
}
fn wizard() -> Wizard {
    Wizard::new(
        "release",
        vec![
            StepSpec::new("version", "Target version")
                .subtitle("Name the semantic version and target release channel."),
            StepSpec::new("checks", "Safety checks")
                .subtitle("Confirm automated verification before publishing."),
            StepSpec::new("notes", "Release notes")
                .subtitle("Optional summary copied to the changelog.")
                .optional(true),
            StepSpec::new("review", "Review & ship")
                .subtitle("Confirm the configuration before publishing the release."),
        ],
    )
    .unwrap()
}
fn transfer() -> TransferList {
    let items = vec![
        TransferItem::new("us-east", "US East")
            .detail("Virginia · Primary")
            .locked(true),
        TransferItem::new("eu-west", "EU West").detail("Dublin · Edge"),
        TransferItem::new("us-west", "US West").detail("Oregon · Edge"),
        TransferItem::new("eu-central", "EU Central").detail("Frankfurt · Edge"),
        TransferItem::new("ap-south", "AP South").detail("Sydney · Edge"),
        TransferItem::new("ap-northeast", "AP Northeast").detail("Tokyo · Edge"),
        TransferItem::new("sa-east", "SA East").detail("Sao Paulo · Edge"),
    ];
    TransferList::new(
        "regions",
        Transfer::new(items, vec!["us-east".into(), "eu-west".into()], Some(5)).unwrap(),
    )
}
impl State {
    pub fn validate_release(&self, step: &str) -> Result<(), String> {
        match step {
            "version" => {
                let v = self.release.version.text.trim();
                if v.is_empty() || !v.starts_with('v') {
                    return Err("Enter a version starting with 'v' (e.g. v0.4.0)".into());
                }
                Ok(())
            }
            "checks" => {
                if !self.release.tests_green {
                    return Err("Automated tests must pass before shipping".into());
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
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
