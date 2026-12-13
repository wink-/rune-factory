//! A virtual Rune grid over typed records. Filtering and ordering only move indices.
use rune_kit_core::{Cell, SortDir, Table, TableState};
use std::cmp::Ordering;

pub trait Record {
    /// Unique and stable across sorts and filters.
    fn id(&self) -> &str;
    fn compare(&self, other: &Self, column: &str) -> Ordering;
}

pub struct DataTable<R> {
    pub state: TableState,
    records: Vec<R>,
    visible: Vec<usize>,
}

impl<R: Record + 'static> DataTable<R> {
    pub fn new(key: &str, records: Vec<R>) -> Self {
        Self {
            state: TableState::new().key(key).multi_select(true),
            visible: (0..records.len()).collect(),
            records,
        }
    }

    pub fn total(&self) -> usize {
        self.records.len()
    }

    pub fn rows(&self) -> impl ExactSizeIterator<Item = &R> {
        self.visible.iter().map(|&i| &self.records[i])
    }

    /// Rebuild only when a filter changes. Hidden selections keep their IDs.
    pub fn filter(&mut self, keep: impl Fn(&R) -> bool) {
        self.visible.clear();
        self.visible.extend(
            self.records
                .iter()
                .enumerate()
                .filter_map(|(i, r)| keep(r).then_some(i)),
        );
        self.sort();
    }

    /// Apply Rune's current header order after a click or a call to set_sort.
    pub fn sort(&mut self) {
        let Some((column, direction)) = self.state.sort() else {
            self.visible.sort_unstable();
            return;
        };
        self.visible.sort_unstable_by(|&a, &b| {
            let order = self.records[a].compare(&self.records[b], column);
            let order = match direction {
                SortDir::Ascending => order,
                SortDir::Descending => order.reverse(),
            };
            // Resolve ties in input order, independent of previous header clicks.
            order.then(a.cmp(&b))
        });
    }

    fn row(&self, index: usize) -> &R {
        &self.records[self.visible[index]]
    }

    /// Supply accessors into your app state, then add columns and handlers as usual.
    pub fn grid<S: 'static>(
        get: fn(&S) -> &Self,
        edit: fn(&mut S) -> &mut Self,
        cell: impl Fn(&R, &str) -> Cell + 'static,
    ) -> Table<S> {
        Table::new(
            move |s: &S| &get(s).state,
            move |s: &mut S| &mut edit(s).state,
            move |s: &S| get(s).visible.len(),
            move |s: &S, i| get(s).row(i).id().into(),
        )
        .cell(move |s, i, column| cell(get(s).row(i), column))
        .scroll_wide(true)
        .scroll_bar(true)
        .zebra(true)
    }
}
