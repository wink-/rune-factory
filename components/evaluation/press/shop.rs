use rune_extras::{
    kit::{GraphEdge, GraphNode, NodeGraphState, PortEndpoint, PortSpec},
    *,
};

pub fn press() -> Form {
    Form::new(
        "press",
        vec![
            Field::text("name", "Machine", "Studio 02", true),
            Field::number("bleed", "Bleed in mm", 3, 0, 12),
            Field::number("dpi", "Image DPI", 300, 72, 1200),
            Field::flag("duplex", "Double-sided", false),
            Field::flag("proof", "Proof required", true),
        ],
    )
    .unwrap()
}

pub fn production() -> TreeGrid {
    TreeGrid::new(
        "floor",
        &["Station", "Lead", "Status"],
        vec![
            Branch::new(
                "pre",
                &["Prepress", "Rae", "Open"],
                vec![
                    Branch::new("proof", &["PDF proofs", "Rae", "Ready"], vec![]),
                    Branch::new("plates", &["Plates", "Ben", "In use"], vec![]),
                ],
            ),
            Branch::new(
                "print",
                &["Printing", "Ari", "Open"],
                vec![
                    Branch::new(
                        "digital",
                        &["Digital", "Ari", "In use"],
                        vec![
                            Branch::new("studio-1", &["Studio 01", "Jo", "In use"], vec![]),
                            Branch::new("studio-2", &["Studio 02", "Ari", "Ready"], vec![]),
                        ],
                    ),
                    Branch::new("offset", &["Offset", "Tess", "Ready"], vec![]),
                ],
            ),
            Branch::new(
                "finish",
                &["Finishing", "Sam", "Open"],
                vec![
                    Branch::new("cut", &["Guillotine", "Sam", "Ready"], vec![]),
                    Branch::new("bind", &["Binding", "Jo", "In use"], vec![]),
                ],
            ),
        ],
    )
    .unwrap()
}

pub fn stock() -> Spreadsheet {
    let cells = [
        [
            "Stock", "On hand", "Reserved", "Incoming", "Supplier", "Delivery",
        ],
        ["Matte", "3600", "2200", "1000", "Field Mill", "Mon"],
        ["Silk", "900", "700", "2000", "Freya", "Tue"],
        ["Linen", "650", "300", "500", "Field Mill", "Thu"],
        ["Kraft", "750", "630", "0", "Calico", "Fri"],
        ["Vellum", "200", "180", "500", "Calico", "Fri"],
        ["", "", "", "", "", ""],
        ["", "", "", "", "", ""],
    ]
    .into_iter()
    .map(|row| row.into_iter().map(String::from).collect())
    .collect();
    Spreadsheet::new("stock", Sheet::new(cells).unwrap())
}

pub fn schedule() -> Plan {
    let tasks = [
        ("proof", "Proof", "Rae", 0, 3, None),
        ("plates", "Plates", "Ben", 3, 3, Some("proof")),
        ("run", "Print", "Ari", 6, 4, Some("plates")),
        ("bind", "Bind", "Jo", 10, 4, Some("run")),
        ("box", "Pack", "Sam", 14, 3, Some("bind")),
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
    Plan::new("run", tasks).unwrap()
}

pub fn workflow() -> Workflow {
    let mut graph = NodeGraphState::new();
    for (id, name, pos) in [
        ("proof", "Approve proof", [-348., -110.]),
        ("run", "Print signatures", [-90., -110.]),
        ("bind", "Bind books", [168., -110.]),
    ] {
        graph.add_node(
            GraphNode::new(id, name, pos)
                .port(PortSpec::input("in", "Input"))
                .port(PortSpec::output("out", "Output")),
        );
    }
    for (from, to) in [("proof", "run"), ("run", "bind")] {
        graph.add_edge(GraphEdge::new(
            format!("{from}-{to}"),
            PortEndpoint::new(from, "out"),
            PortEndpoint::new(to, "in"),
        ));
    }
    Workflow::new("steps", graph)
}

pub fn job_board() -> Kanban {
    let lanes = vec![
        Lane::new("prep", "Prepress"),
        Lane::new("press", "On Press").wip_limit(2),
        Lane::new("bind", "Bindery").wip_limit(2),
        Lane::new("ship", "Shipping"),
    ];
    let cards = vec![
        Card::new("j-401", "Bay Bakery menus", "prep")
            .assignee("Rae")
            .priority(Priority::High)
            .tags(["rush", "matte"]),
        Card::new("j-402", "Autumn lookbook", "press")
            .assignee("Ari")
            .priority(Priority::Urgent)
            .tags(["foil", "rush"]),
        Card::new("j-403", "Roastery sleeves", "press")
            .assignee("Tess")
            .priority(Priority::Normal)
            .tags(["kraft"]),
        Card::new("j-404", "Gallery catalog", "bind")
            .assignee("Jo")
            .priority(Priority::High)
            .tags(["bind"]),
        Card::new("j-405", "Concert posters", "ship")
            .assignee("Sam")
            .priority(Priority::Low)
            .tags(["matte"]),
    ];
    Kanban::new("jobs", Board::new(lanes, cards).unwrap())
}

pub fn finishes() -> TagPicker {
    let options = vec![
        TagOption::new("matte-uv", "Matte UV")
            .detail("Soft anti-glare coating")
            .tone(TagTone::Accent),
        TagOption::new("foil", "Gold Foil")
            .detail("Hot-stamped metallic foil")
            .tone(TagTone::Warning),
        TagOption::new("die-cut", "Die Cut")
            .detail("Custom silhouette trim")
            .tone(TagTone::Danger),
        TagOption::new("smyth", "Smyth Sewn")
            .detail("Lay-flat thread binding")
            .tone(TagTone::Success),
        TagOption::new("spot-gloss", "Spot Gloss")
            .detail("Raised gloss highlights")
            .tone(TagTone::Accent),
        TagOption::new("emboss", "Blind Emboss")
            .detail("Uninked raised impression")
            .tone(TagTone::Neutral),
    ];
    let policy = TagPolicy {
        max_tags: Some(5),
        allow_custom: true,
        max_len: 24,
    };
    TagPicker::new(
        "finishes",
        TokenSet::new(options, vec!["matte-uv".into(), "foil".into()], policy).unwrap(),
    )
}

pub fn setup_wizard() -> Wizard {
    Wizard::new(
        "setup",
        vec![
            StepSpec::new("stock", "Paper stock")
                .subtitle("Confirm mill stock and weight loaded on the feeder."),
            StepSpec::new("plates", "Ink & plates")
                .subtitle("Verify plate lock and color calibration bars."),
            StepSpec::new("notes", "Operator note")
                .subtitle("Optional shift handoff instructions.")
                .optional(true),
            StepSpec::new("approve", "Approve run")
                .subtitle("Review setup summary before starting the press."),
        ],
    )
    .unwrap()
}

pub fn crew() -> TransferList {
    let items = vec![
        TransferItem::new("ari", "Ari")
            .detail("Lead press · Offset")
            .locked(true),
        TransferItem::new("rae", "Rae").detail("Prepress · Proofs"),
        TransferItem::new("ben", "Ben").detail("Platemaking"),
        TransferItem::new("tess", "Tess").detail("Offset operator"),
        TransferItem::new("jo", "Jo").detail("Bindery lead"),
        TransferItem::new("sam", "Sam").detail("Cutting & packing"),
    ];
    TransferList::new(
        "crew",
        Transfer::new(items, vec!["ari".into(), "rae".into()], Some(4)).unwrap(),
    )
}
