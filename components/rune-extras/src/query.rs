use crate::{Bind, Op, Query, muted};
use rune::{El, TextEdit, col, row, spacer};
use rune_kit_core::{Button, ButtonVariant, Kit, TextInput};
use std::collections::HashMap;

/// Parallel node IDs preserve editor identity when a sibling is deleted.
struct Node {
    key: usize,
    children: Vec<Node>,
}
impl Node {
    fn build(q: &Query, next: &mut usize, values: &mut HashMap<usize, TextEdit>) -> Self {
        let key = *next;
        *next += 1;
        let children = match q {
            Query::Rule { value, .. } => {
                values.insert(key, TextEdit::new(value));
                vec![]
            }
            Query::Group { children, .. } => children
                .iter()
                .map(|c| Self::build(c, next, values))
                .collect(),
        };
        Self { key, children }
    }
    fn find(&self, key: usize) -> Option<Vec<usize>> {
        if self.key == key {
            return Some(vec![]);
        }
        self.children.iter().enumerate().find_map(|(i, c)| {
            c.find(key).map(|mut p| {
                p.insert(0, i);
                p
            })
        })
    }
    fn at_mut(&mut self, path: &[usize]) -> &mut Self {
        let mut node = self;
        for &i in path {
            node = &mut node.children[i];
        }
        node
    }
    fn forget(&self, values: &mut HashMap<usize, TextEdit>) {
        values.remove(&self.key);
        for child in &self.children {
            child.forget(values);
        }
    }
}
pub struct QueryBuilder {
    key: String,
    fields: Vec<&'static str>,
    query: Query,
    nodes: Node,
    next: usize,
    values: HashMap<usize, TextEdit>,
}
impl QueryBuilder {
    pub fn new(key: &str, fields: Vec<&'static str>, query: Query) -> Self {
        assert!(!fields.is_empty(), "Provide at least one field");
        let query = match query {
            Query::Rule { .. } => Query::group(true, vec![query]),
            other => other,
        };
        let mut next = 0;
        let mut values = HashMap::new();
        let nodes = Node::build(&query, &mut next, &mut values);
        Self {
            key: key.into(),
            fields,
            query,
            nodes,
            next,
            values,
        }
    }
    pub fn query(&self) -> &Query {
        &self.query
    }
    pub fn actions<S: 'static>(a: &mut crate::shortcuts::Actions<S>, b: Bind<S, Self>) {
        for (id, group) in [("query.rule", false), ("query.group", true)] {
            a.on(id, move |s, tx| {
                let m = (b.edit)(s);
                m.add(m.nodes.key, group, tx);
            });
        }
    }
    fn item(&mut self, id: usize) -> Option<&mut Query> {
        self.query.at_mut(&self.nodes.find(id)?)
    }
    fn add(&mut self, id: usize, group: bool, tx: &mut rune::Tx) {
        let Some(path) = self.nodes.find(id) else {
            return;
        };
        let rule = Query::rule(self.fields[0], Op::Contains, "");
        let q = if group {
            Query::group(false, vec![rule])
        } else {
            rule
        };
        if let Some(Query::Group { children, .. }) = self.query.at_mut(&path) {
            let node = Node::build(&q, &mut self.next, &mut self.values);
            let value = node.children.first().unwrap_or(&node).key;
            self.nodes.at_mut(&path).children.push(node);
            children.push(q);
            reveal(tx, format!("{}-{value}-value", self.key));
        }
    }
    fn remove(&mut self, id: usize, tx: &mut rune::Tx) {
        let Some(mut path) = self.nodes.find(id) else {
            return;
        };
        if let Some(index) = path.pop()
            && let Some(Query::Group { children, .. }) = self.query.at_mut(&path)
        {
            let parent = self.nodes.at_mut(&path);
            parent.children.remove(index).forget(&mut self.values);
            children.remove(index);
            // Prefer the next sibling, then the previous one, then the group's Add button.
            let sibling = parent
                .children
                .get(index)
                .or_else(|| parent.children.last());
            let target = match sibling {
                Some(node) if self.values.contains_key(&node.key) => {
                    format!("{}-{}-value", self.key, node.key)
                }
                Some(node) => format!("{}-{}-mode", self.key, node.key),
                None => format!("{}-{}-add", self.key, parent.key),
            };
            reveal(tx, target);
        }
    }
    fn node<S: 'static>(
        &self,
        k: &Kit,
        b: Bind<S, Self>,
        q: &Query,
        n: &Node,
        compact: bool,
    ) -> El {
        let id = n.key;
        let key = format!("{}-{id}", self.key);
        let remove = || {
            Button::new("Remove")
                .variant(ButtonVariant::Ghost)
                .on_press(move |s: &mut S, tx: &mut rune::Tx| (b.edit)(s).remove(id, tx))
                .build(k)
                .key(format!("{key}-remove"))
        };
        match q {
            Query::Rule { field, op, .. } => {
                let selectors = row()
                    .center_y()
                    .gap(6.)
                    .child(
                        Button::new(field)
                            .help("Change field")
                            .on_press(move |s: &mut S| {
                                let m = (b.edit)(s);
                                let fields = &m.fields;
                                if let Some(p) = m.nodes.find(id)
                                    && let Some(Query::Rule { field, .. }) = m.query.at_mut(&p)
                                {
                                    let i = fields
                                        .iter()
                                        .position(|f| f == field)
                                        .map_or(0, |i| (i + 1) % fields.len());
                                    *field = fields[i].into();
                                }
                            })
                            .build(k)
                            .key(format!("{key}-field")),
                    )
                    .child(
                        Button::new(op.label())
                            .help("Change comparison")
                            .on_press(move |s: &mut S| {
                                if let Some(Query::Rule { op, .. }) = (b.edit)(s).item(id) {
                                    *op = op.next()
                                }
                            })
                            .build(k)
                            .key(format!("{key}-op")),
                    );
                let value = TextInput::new(&self.values[&id])
                    .label(format!("{} {}", field, op.label()))
                    .placeholder("Value")
                    .width(None)
                    .on_edit_opt(move |s: &mut S| (b.edit)(s).values.get_mut(&id))
                    .on_change(move |s: &mut S, _| {
                        let m = (b.edit)(s);
                        if let Some(edit) = m.values.get(&id) {
                            let text = edit.text.clone();
                            if let Some(Query::Rule { value, .. }) = m.item(id) {
                                *value = text;
                            }
                        }
                    })
                    .build(k)
                    .shrink()
                    .min_w(0.)
                    .key(format!("{key}-value"))
                    .key_context("Typing");
                if compact {
                    col()
                        .gap(6.)
                        .child(selectors.child(spacer()).child(remove()))
                        .child(value)
                } else {
                    row()
                        .gap(10.)
                        .center_y()
                        .child(selectors)
                        .child(value)
                        .child(remove())
                }
            }
            Query::Group { all, children } => {
                let mut head = row()
                    .center_y()
                    .gap(6.)
                    .child(
                        Button::new(if *all { "All" } else { "Any" })
                            .variant(ButtonVariant::Contrast)
                            .help("Toggle all or any conditions")
                            .on_press(move |s: &mut S| {
                                if let Some(Query::Group { all, .. }) = (b.edit)(s).item(id) {
                                    *all = !*all
                                }
                            })
                            .build(k)
                            .key(format!("{key}-mode")),
                    )
                    .child(
                        Button::new("+ Rule")
                            .on_press(move |s: &mut S, tx: &mut rune::Tx| {
                                (b.edit)(s).add(id, false, tx)
                            })
                            .build(k)
                            .key(format!("{key}-add")),
                    )
                    .child(
                        Button::new("+ Group")
                            .on_press(move |s: &mut S, tx: &mut rune::Tx| {
                                (b.edit)(s).add(id, true, tx)
                            })
                            .build(k)
                            .key(format!("{key}-group")),
                    );
                if id != 0 {
                    head = head.child(spacer()).child(remove());
                }
                let mut group = col()
                    .padding(if compact { 6. } else { 14. })
                    .gap(12.)
                    .radius(9.)
                    .border(1., k.c.border_weak)
                    .child(head);
                if children.is_empty() {
                    group = group.child(muted("Add a condition to narrow the results", k));
                }
                for (child, node) in children.iter().zip(&n.children) {
                    group = group.child(
                        self.node(k, b, child, node, compact)
                            .key(format!("clause-{}", node.key)),
                    );
                }
                group
            }
        }
    }
    pub fn view<S: 'static>(s: &S, k: &Kit, b: Bind<S, Self>, compact: bool) -> El {
        let m = (b.get)(s);
        col()
            .grow(1.)
            .min_h(0.)
            .scroll(Default::default())
            .child(m.node(k, b, &m.query, &m.nodes, compact))
    }
}

fn reveal(tx: &mut rune::Tx, key: String) {
    tx.scroll_into_view(&key);
    tx.focus(key, true);
}
