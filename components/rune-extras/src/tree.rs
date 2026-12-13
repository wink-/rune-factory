use crate::Bind;
use rune::{El, col};
use rune_kit_core::{
    Button, Cell, Kit, Table, TableColumn, TableRowNesting, TableState, TableStyle,
};
use std::collections::HashSet;

pub struct Branch {
    pub id: String,
    pub cells: Vec<String>,
    pub children: Vec<Branch>,
}
impl Branch {
    pub fn new(id: &str, cells: &[&str], children: Vec<Branch>) -> Self {
        Self {
            id: id.into(),
            cells: cells.iter().map(|s| s.to_string()).collect(),
            children,
        }
    }
}
struct Entry {
    id: String,
    cells: Vec<String>,
    depth: u32,
    branch: bool,
}
pub struct TreeGrid {
    key: String,
    headers: Vec<String>,
    entries: Vec<Entry>,
    visible: Vec<usize>,
    open: HashSet<String>,
    table: TableState,
}
impl TreeGrid {
    pub fn actions<S: 'static>(a: &mut crate::shortcuts::Actions<S>, b: Bind<S, Self>) {
        a.on("tree.expand", move |s, _| (b.edit)(s).expand(true));
        a.on("tree.collapse", move |s, _| (b.edit)(s).expand(false));
    }

    pub fn new(key: &str, headers: &[&str], branches: Vec<Branch>) -> Result<Self, String> {
        let mut tree = Self {
            key: key.into(),
            headers: headers.iter().map(|s| s.to_string()).collect(),
            entries: vec![],
            visible: vec![],
            open: HashSet::new(),
            table: TableState::new().key(key),
        };
        if headers.is_empty() {
            return Err("Provide a tree column".into());
        }
        tree.extend(branches, 0, &mut HashSet::new())?;
        tree.expand(true);
        Ok(tree)
    }
    fn extend(
        &mut self,
        branches: Vec<Branch>,
        depth: u32,
        ids: &mut HashSet<String>,
    ) -> Result<(), String> {
        for Branch {
            id,
            cells,
            children,
        } in branches
        {
            if id.is_empty() || !ids.insert(id.clone()) || cells.len() != self.headers.len() {
                return Err("Check tree IDs and field counts".into());
            }
            self.entries.push(Entry {
                id,
                cells,
                depth,
                branch: !children.is_empty(),
            });
            self.extend(children, depth + 1, ids)?;
        }
        Ok(())
    }
    /// Stable row ID selected by pointer or keyboard.
    pub fn selection(&self) -> Option<&str> {
        self.table.selected().next()
    }
    pub fn visible_count(&self) -> usize {
        self.visible.len()
    }
    pub fn expand(&mut self, all: bool) {
        self.open.clear();
        if all {
            self.open.extend(
                self.entries
                    .iter()
                    .filter(|r| r.branch)
                    .map(|r| r.id.clone()),
            );
        }
        self.refresh();
    }
    fn refresh(&mut self) {
        self.visible.clear();
        let mut limit = u32::MAX;
        for (i, e) in self.entries.iter().enumerate() {
            if e.depth > limit {
                continue;
            }
            self.visible.push(i);
            limit = if e.branch && !self.open.contains(&e.id) {
                e.depth
            } else {
                u32::MAX
            };
        }
    }
    pub fn toggle(&mut self, id: &str, open: bool) {
        if open {
            self.open.insert(id.into());
        } else {
            self.open.remove(id);
        }
        self.refresh();
    }
    fn entry(&self, i: usize) -> &Entry {
        &self.entries[self.visible[i]]
    }
    pub fn view<S: 'static>(s: &S, k: &Kit, b: Bind<S, Self>, name: &str) -> El {
        let m = (b.get)(s);
        let mut t = Table::new(
            move |s: &S| &(b.get)(s).table,
            move |s: &mut S| &mut (b.edit)(s).table,
            move |s: &S| (b.get)(s).visible_count(),
            move |s: &S, i| (b.get)(s).entry(i).id.as_str().into(),
        )
        .name(name)
        .tree_column("0")
        .scroll_wide(true)
        .scroll_bar(true)
        .zebra(true)
        .style(TableStyle {
            row_height: 39.,
            ..TableStyle::from_kit(k)
        })
        .row_nesting(move |s, i| {
            let m = (b.get)(s);
            let r = m.entry(i);
            TableRowNesting::new(r.depth, r.branch.then(|| m.open.contains(&r.id)))
        })
        .on_toggle(move |s, id, open, _| (b.edit)(s).toggle(id, open))
        .cell(move |s, i, id| {
            let e = (b.get)(s).entry(i);
            let cell = Cell::text(&e.cells[id.parse::<usize>().unwrap()]);
            if e.branch || id == "0" {
                cell
            } else {
                cell.muted()
            }
        });
        for (i, name) in m.headers.iter().enumerate() {
            t = t.column(
                TableColumn::new(i.to_string(), name)
                    .min(if i == 0 { 212. } else { 116. })
                    .flex(if i == 0 { 1.7 } else { 1. }),
            );
        }
        let all = m.visible_count() == m.entries.len();
        col()
            .gap(12.)
            .grow(1.)
            .min_h(0.)
            .child(
                rune::row()
                    .center_y()
                    .gap(12.)
                    .child(
                        Button::new(if all { "Collapse all" } else { "Expand all" })
                            .on_press(move |s: &mut S| (b.edit)(s).expand(!all))
                            .build(k)
                            .key(format!("{}-expand", m.key)),
                    )
                    .child(crate::muted(format!("{} visible", m.visible_count()), k)),
            )
            .child(t.build(s, k).grow(1.).min_h(0.))
    }
}
