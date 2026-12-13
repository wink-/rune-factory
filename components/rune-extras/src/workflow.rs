use crate::{Bind, muted};
use rune::{El, col, row};
use rune_kit_core::{
    Button, ChangePhase, GraphEdge, GraphNode, GridStyle, Kit, NodeGraph, NodeGraphChange,
    NodeGraphState, PortSpec,
};

#[derive(Clone, PartialEq)]
struct Revision {
    nodes: Vec<GraphNode>,
    edges: Vec<GraphEdge>,
}
impl Revision {
    fn from(g: &NodeGraphState) -> Self {
        Self {
            nodes: g.nodes().to_vec(),
            edges: g.edges().to_vec(),
        }
    }
}
/// Snapshot only committed graph changes. Selection, camera and live drag previews stay local.
pub struct Workflow {
    key: String,
    graph: NodeGraphState,
    past: Vec<Revision>,
    current: Revision,
    future: Vec<Revision>,
    serial: usize,
}
impl Workflow {
    pub fn new(key: &str, mut graph: NodeGraphState) -> Self {
        graph.set_allow_cycles(false);
        Self {
            key: key.into(),
            current: Revision::from(&graph),
            past: vec![],
            future: vec![],
            graph,
            serial: 0,
        }
    }
    pub fn graph(&self) -> &NodeGraphState {
        &self.graph
    }
    fn commit(&mut self) {
        let rev = Revision::from(&self.graph);
        if rev != self.current {
            self.past.push(std::mem::replace(&mut self.current, rev));
            if self.past.len() > 100 {
                self.past.remove(0);
            }
            self.future.clear();
        }
    }
    pub fn add(&mut self, node: GraphNode) {
        self.graph.add_node(node);
        self.commit();
    }
    /// Record a compound host edit as one undo step.
    pub fn revise(&mut self, edit: impl FnOnce(&mut NodeGraphState)) {
        edit(&mut self.graph);
        self.commit();
    }
    pub fn fit(&mut self, tx: &mut rune::Tx) {
        self.graph.fit_graph(tx);
    }
    fn restore(&mut self, rev: Revision, tx: &mut rune::Tx) {
        let camera = self.graph.viewport_snapshot();
        let mut graph = NodeGraphState::new().with_allow_cycles(false);
        graph.set_snap_grid(self.graph.snap_grid());
        for node in &rev.nodes {
            graph.add_node(node.clone());
        }
        for edge in &rev.edges {
            graph.add_edge(edge.clone());
        }
        graph.restore_viewport(camera, tx);
        self.graph = graph;
        self.current = rev;
    }
    pub fn undo(&mut self, tx: &mut rune::Tx) {
        let m = self;
        if let Some(prev) = m.past.pop() {
            m.future.push(m.current.clone());
            m.restore(prev, tx);
        }
    }
    pub fn redo(&mut self, tx: &mut rune::Tx) {
        let m = self;
        if let Some(next) = m.future.pop() {
            m.past.push(m.current.clone());
            m.restore(next, tx);
        }
    }

    pub fn actions<S: 'static>(s: &S, a: &mut crate::shortcuts::Actions<S>, b: Bind<S, Self>) {
        a.on("graph.fit", move |s, tx| (b.edit)(s).fit(tx));
        let m = (b.get)(s);
        if !m.past.is_empty() {
            a.on("graph.undo", move |s, tx| (b.edit)(s).undo(tx));
        }
        if !m.future.is_empty() {
            a.on("graph.redo", move |s, tx| (b.edit)(s).redo(tx));
        }
    }
    pub fn view<S: 'static>(s: &S, k: &Kit, b: Bind<S, Self>, size: [f32; 2]) -> El {
        let key = &(b.get)(s).key;
        let add = Button::new("Add step")
            .on_press(move |s: &mut S, tx: &mut rune::Tx| {
                let m = (b.edit)(s);
                let id = loop {
                    m.serial += 1;
                    let id = format!("step-{}", m.serial);
                    if !m.graph.nodes().iter().any(|n| n.id.as_str() == id) {
                        break id;
                    }
                };
                m.add(
                    GraphNode::new(
                        id,
                        format!("Step {}", m.serial),
                        [
                            -90. + 30. * (m.serial % 6) as f32,
                            90. + 26. * (m.serial % 6) as f32,
                        ],
                    )
                    .port(PortSpec::input("in", "In"))
                    .port(PortSpec::output("out", "Out")),
                );
                m.graph.fit_graph(tx);
            })
            .build(k)
            .key(format!("{key}-add"));
        Self::view_with_action(s, k, b, size, add)
    }
    /// Use a domain-specific insertion action and retain Kit interaction and history.
    pub fn view_with_action<S: 'static>(
        s: &S,
        k: &Kit,
        b: Bind<S, Self>,
        size: [f32; 2],
        action: El,
    ) -> El {
        let m = (b.get)(s);
        let key = &m.key;
        let controls = row()
            .gap(7.)
            .center_y()
            .child(action)
            .child(
                Button::new("Fit")
                    .on_press(move |s: &mut S, tx: &mut rune::Tx| (b.edit)(s).fit(tx))
                    .build(k)
                    .key(format!("{key}-fit")),
            )
            .child(
                Button::new("Undo")
                    .disabled(m.past.is_empty())
                    .on_press(move |s: &mut S, tx: &mut rune::Tx| {
                        (b.edit)(s).undo(tx);
                    })
                    .build(k)
                    .key(format!("{key}-undo")),
            )
            .child(
                Button::new("Redo")
                    .disabled(m.future.is_empty())
                    .on_press(move |s: &mut S, tx: &mut rune::Tx| {
                        (b.edit)(s).redo(tx);
                    })
                    .build(k)
                    .key(format!("{key}-redo")),
            );
        let graph = NodeGraph::new(move |s: &mut S| &mut (b.edit)(s).graph)
            .key(key)
            .label("Workflow editor")
            .grid(GridStyle::Dots { spacing: 28. })
            .on_change(move |s, change, _| match change {
                NodeGraphChange::SelectionChanged { .. }
                | NodeGraphChange::MoveNodes {
                    phase: ChangePhase::Begin | ChangePhase::Update | ChangePhase::Cancel,
                    ..
                } => {}
                _ => (b.edit)(s).commit(),
            })
            .build(&m.graph, [size[0], (size[1] - 84.).max(100.)], k)
            .h((size[1] - 84.).max(100.));
        col()
            .gap(12.)
            .grow(1.)
            .min_h(0.)
            .child(controls)
            .child(graph)
            .child(muted(
                format!(
                    "{} steps   ·   {} connections   ·   Cycles disabled",
                    m.graph.nodes().len(),
                    m.graph.edges().len()
                ),
                k,
            ))
    }
}
