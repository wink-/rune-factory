#![forbid(unsafe_code)]
use rune_extras::Workflow;
use rune_kit_core::{GraphNode, NodeGraphState, PortEndpoint, PortSpec, PortTone};
use rune_workbench::*;
use workbench_core::flow::{self, Op};

fn node(id: &str, op: Op, position: [f32; 2]) -> GraphNode {
    let (kind, tone) = match op {
        Op::Input => ("Text input", PortTone::Info),
        Op::Output => ("Text output", PortTone::Success),
        _ => ("Transform", PortTone::Accent),
    };
    let mut n = GraphNode::new(id, op.label(), position)
        .subtitle(kind)
        .size(164., 102.)
        .tone(tone);
    if op != Op::Input {
        n = n.port(PortSpec::input("in", "In").max_connections(1));
    }
    if op != Op::Output {
        n = n.port(PortSpec::output("out", "Out").max_connections(1).tone(tone));
    }
    n
}
fn connect(g: &mut NodeGraphState, src: &str, dst: &str) {
    g.connect(PortEndpoint::new(src, "out"), PortEndpoint::new(dst, "in"))
        .expect("fresh chain endpoints");
}
fn initial() -> NodeGraphState {
    let mut g = NodeGraphState::new().with_snap_grid(14.);
    for (id, op, x) in [
        ("start", Op::Input, -419.),
        ("case", Op::Lower, -195.),
        ("slug", Op::Slug, 29.),
        ("end", Op::Output, 253.),
    ] {
        g.add_node(node(id, op, [x, -51.]));
    }
    for (a, b) in [("start", "case"), ("case", "slug"), ("slug", "end")] {
        connect(&mut g, a, b);
    }
    g
}
#[derive(PartialEq)]
struct Program {
    input: String,
    nodes: Vec<(String, String)>,
    edges: Vec<(String, String)>,
}
impl Program {
    fn read(s: &State) -> Self {
        let g = s.flow.graph();
        Self {
            input: s.input.text.clone(),
            nodes: g
                .nodes()
                .iter()
                .map(|n| (n.id.as_str().into(), n.title.clone()))
                .collect(),
            edges: g
                .edges()
                .iter()
                .map(|e| (e.from.node.as_str().into(), e.to.node.as_str().into()))
                .collect(),
        }
    }
    fn run(&self) -> Result<Vec<(Op, String)>, String> {
        let nodes = self
            .nodes
            .iter()
            .map(|(id, name)| Op::parse(name).map(|op| (id.as_str(), op)))
            .collect::<Result<Vec<_>, _>>()?;
        let edges: Vec<_> = self
            .edges
            .iter()
            .map(|(a, b)| (a.as_str(), b.as_str()))
            .collect();
        flow::execute(&self.input, &nodes, &edges)
    }
}
const APP: &[Spec] = &[
    Spec::new("flow.run", "Run workflow", "mod+enter").in_field(),
    Spec::new("flow.insert", "Insert operation", "mod+i"),
    Spec::new("flow.cycle", "Choose next operation", "mod+j"),
    Spec::new("flow.disconnect", "Unlink result", "mod+shift+x"),
];
struct State {
    keys: Shortcuts,
    look: Appearance,
    flow: Workflow,
    input: TextEdit,
    op: Op,
    serial: usize,
    last: Option<Program>,
    result: Result<Vec<(Op, String)>, String>,
}
impl Default for State {
    fn default() -> Self {
        let mut s = Self {
            keys: Shortcuts::new(&[WINDOW, APP], &[shortcuts::GRAPH]).expect("default bindings"),
            look: Appearance {
                dark: true,
                ..Default::default()
            },
            flow: Workflow::new("flow", initial()),
            input: TextEdit::new("  Studio Notes / December 12  "),
            op: Op::Upper,
            serial: 0,
            last: None,
            result: Ok(vec![]),
        };
        s.run();
        s
    }
}
impl State {
    fn run(&mut self) {
        let program = Program::read(self);
        self.result = program.run();
        self.last = Some(program);
    }
    fn next(&mut self) {
        self.op = match self.op {
            Op::Trim => Op::Upper,
            Op::Upper => Op::Lower,
            Op::Lower => Op::Slug,
            _ => Op::Trim,
        };
    }
    fn insert(&mut self, tx: &mut Tx) {
        self.run();
        if self.result.is_err() {
            return;
        }
        self.serial += 1;
        let id = format!("op-{}", self.serial);
        self.flow.revise(|g| {
            let edge = g
                .edges()
                .iter()
                .find(|e| e.to.node.as_str() == "end")
                .unwrap()
                .clone();
            g.remove_edge(&edge.id);
            let end = g.node_mut(&edge.to.node).unwrap();
            let pos = end.position;
            end.position[0] += 224.;
            g.add_node(node(&id, self.op, pos));
            connect(g, edge.from.node.as_str(), &id);
            connect(g, &id, "end");
        });
        self.flow.fit(tx);
    }
    fn disconnect(&mut self) {
        self.flow.revise(|g| {
            if let Some(e) = g.edges().iter().find(|e| e.to.node.as_str() == "end") {
                let id = e.id.clone();
                g.remove_edge(&id);
            }
        });
        self.run();
    }
}
fn result(s: &State, d: &Design) -> El {
    let out = d.card().gap(6.);
    if s.last.as_ref() != Some(&Program::read(s)) {
        return out
            .child(d.status("Changes pending", Tone::Warning))
            .child(d.heading("Run to update the result"));
    }
    match &s.result {
        Ok(trace) => {
            let path = trace
                .iter()
                .map(|(op, _)| op.label())
                .collect::<Vec<_>>()
                .join("   /   ");
            let value = &trace.last().unwrap().1;
            out.child(
                d.line()
                    .child(d.status("Completed", Tone::Good))
                    .child(spacer())
                    .child(d.caption(path)),
            )
            .child(
                d.heading(if value.is_empty() { "(empty)" } else { value })
                    .key("result"),
            )
        }
        Err(e) => out
            .child(d.status("Invalid workflow", Tone::Error))
            .child(d.heading(e).key("problem")),
    }
}
fn view(s: &State, cx: &mut Cx<State>) -> El {
    let d = Design::new(s.look, Accent::Rose, cx.window_size());
    let input = d
        .line()
        .child(d.label("INPUT").min_w(46.).key("input-label"))
        .child(field(
            &d,
            "input",
            "Text to transform",
            &s.input,
            |s: &mut State| &mut s.input,
        ))
        .child(action(&d, "run", "Run", true, State::run));
    let mut toolbar = d
        .line()
        .child(action(&d, "op", s.op.label(), false, State::next))
        .child(
            Button::new("+ Insert")
                .on_press(State::insert)
                .build(&d.kit)
                .key("insert"),
        );
    if !d.narrow {
        toolbar = toolbar.child(action(&d, "cut", "Unlink result", false, State::disconnect));
    }
    let pad = d.gap + 4.;
    let graph = Workflow::view_with_action(
        s,
        &d.kit,
        bind!(flow),
        [d.width - 2. * pad, d.height - 4. * pad - 2. * d.gap - 98.],
        toolbar,
    );
    let mut card =
        d.card()
            .grow(1.)
            .child(graph)
            .on_layout_tx(|s: &mut State, [_, _, w, _], tx| {
                if w < 940. {
                    s.flow.fit(tx);
                }
            });
    if !d.narrow {
        let help = "Choose a step, then insert before Result. Drag ports to reconnect. Delete removes a selection.";
        card = card.child(d.caption(help));
    }
    let body = d.stack().child(input).child(card).child(result(s, &d));
    let mut commands = Actions::new(bind!(keys));
    Workflow::actions(s, &mut commands, bind!(flow));
    commands.on("flow.run", |s, _| s.run());
    commands.on("flow.cycle", |s, _| s.next());
    commands.on("flow.insert", State::insert);
    commands.on("flow.disconnect", |s, _| s.disconnect());
    window(
        s,
        &d,
        bind!(look),
        commands,
        "Text workflow",
        "Automation studio   /   Local text transformations",
        body,
    )
}
fn main() {
    rune::run(AppSpec {
        init: || {
            let mut s = State::default();
            if !rune::is_headless() {
                s.keys.use_local_profile("automate");
            }
            s
        },
        scenes: &[
            ("workflow", |_: &mut State| {}),
            ("disconnected", |s| {
                s.look.dark = false;
                s.disconnect()
            }),
            ("pending", |s| s.input = TextEdit::new("New file name")),
        ],
        ..spec("Text workflow", view)
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    use rune_workbench::check::*;
    #[test]
    fn validate_insert_and_replay() {
        let mut u = ui(State::default(), view, 1120.);
        fill(&mut u, "input", "The Blue Sky");
        assert!(u.find("result").is_none());
        tap(&mut u, "insert");
        tap(&mut u, "run");
        assert_eq!(
            u.state.result.as_ref().unwrap().last().unwrap().1,
            "THE-BLUE-SKY"
        );
        tap(&mut u, "flow-undo");
        tap(&mut u, "run");
        assert_eq!(
            u.state.result.as_ref().unwrap().last().unwrap().1,
            "the-blue-sky"
        );
        tap(&mut u, "flow-redo");
        tap(&mut u, "cut");
        tap(&mut u, "run");
        assert!(u.find("problem").is_some());
        tap(&mut u, "flow-undo");
        tap(&mut u, "run");
        assert_eq!(u.state.result.as_ref().unwrap().len(), 5);
    }
    #[test]
    fn initial_chain_is_fully_visible_at_minimum_width() {
        let u = ui(State::default(), view, 480.);
        let g = u.state.flow.graph();
        let [_, _, width, h] = u.presented("flow").unwrap().0;
        assert_eq!(g.visible_node_ids([width, h], 0.).len(), 4);
        for n in g.nodes() {
            let [x, y] = g.world_to_screen(n.position);
            assert!(x >= 0. && x + n.size[0] * g.scale() <= width);
            assert!(y >= 0. && y + n.size[1] * g.scale() <= h);
        }
        assert!(u.presented("input-label").unwrap().0[2] >= 46.);
    }
    #[test]
    fn responsive() {
        sizes(
            view,
            &["flow", "flow-redo", "op", "insert", "run", "result"],
        );
    }
    #[test]
    fn keyboard_automate() {
        let mut u = ui(State::default(), view, 1120.);
        let before = u.state.flow.graph().nodes().len();
        press(&mut u, "mod+i");
        assert_eq!(u.state.flow.graph().nodes().len(), before + 1);
        press(&mut u, "mod+z");
        assert_eq!(u.state.flow.graph().nodes().len(), before);
        press(&mut u, "mod+shift+z");
        assert_eq!(u.state.flow.graph().nodes().len(), before + 1);
        press(&mut u, "mod+enter");
        assert!(u.find("result").is_some());
    }
}
