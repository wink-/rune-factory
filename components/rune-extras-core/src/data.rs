use crate::SearchQuery;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

pub type Setter<R> = Box<dyn Fn(&mut R, &str) -> Result<(), String> + Send + Sync>;
type Comparator<R> = Box<dyn Fn(&R, &R) -> Ordering + Send + Sync>;
type IntegerKey<R> = fn(&R) -> u32;
type Predicate<R> = Box<dyn Fn(&R) -> bool>;

/// Column IDs are persisted. Display strings are never used for numeric comparisons.
pub struct Column<R> {
    pub id: String,
    pub title: String,
    pub value: Box<dyn Fn(&R) -> String + Send + Sync>,
    pub compare: Comparator<R>,
    pub write: Option<Setter<R>>,
    pub width: f32,
    pub numeric: bool,
}
impl<R> Column<R> {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        value: impl Fn(&R) -> String + Send + Sync + 'static,
        compare: impl Fn(&R, &R) -> Ordering + Send + Sync + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            value: Box::new(value),
            compare: Box::new(compare),
            write: None,
            width: 0.,
            numeric: false,
        }
    }
    pub fn numeric(mut self) -> Self {
        self.numeric = true;
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    pub fn editable(
        mut self,
        write: impl Fn(&mut R, &str) -> Result<(), String> + Send + Sync + 'static,
    ) -> Self {
        self.write = Some(Box::new(write));
        self
    }
}

/// Stable row lookup, cached search keys and a sorted permutation. Only filtered
/// views need a second permutation. Narrowing a search can reuse its last matches.
pub struct Data<R> {
    columns: Vec<Column<R>>,
    records: Vec<R>,
    key: fn(&R) -> &str,
    lookup: HashMap<String, usize>,
    keys: Vec<String>,
    order: Vec<usize>,
    visible: Vec<usize>,
    sort: Option<(usize, bool)>,
    integer_keys: Vec<Option<IntegerKey<R>>>,
    query: SearchQuery,
    predicate: Option<Predicate<R>>,
}
impl<R> Data<R> {
    pub fn new(
        records: Vec<R>,
        key: fn(&R) -> &str,
        columns: Vec<Column<R>>,
    ) -> Result<Self, String> {
        let mut ids = HashSet::new();
        if columns.is_empty()
            || columns.iter().any(|c| {
                c.id.is_empty() || !ids.insert(&c.id) || !c.width.is_finite() || c.width < 0.
            })
        {
            return Err("Supply distinct, named columns with nonnegative widths".into());
        }
        let mut lookup = HashMap::with_capacity(records.len());
        for (i, r) in records.iter().enumerate() {
            let id = key(r);
            if id.is_empty() || lookup.insert(id.to_owned(), i).is_some() {
                return Err(format!("Missing or duplicate row ID {id}"));
            }
        }
        let keys = Self::index_all(&columns, &records);
        let order = (0..records.len()).collect::<Vec<_>>();
        Ok(Self {
            integer_keys: vec![None; columns.len()],
            columns,
            records,
            key,
            lookup,
            keys,
            visible: Vec::new(),
            order,
            sort: None,
            query: SearchQuery::default(),
            predicate: None,
        })
    }
    fn index_all(cols: &[Column<R>], records: &[R]) -> Vec<String> {
        records.iter().map(|r| Self::index(cols, r)).collect()
    }
    fn index(cols: &[Column<R>], r: &R) -> String {
        let mut s = String::new();
        for col in cols {
            s.push_str(&(col.value)(r));
            s.push('\t');
        }
        // ASCII is the common path: lowercase in place instead of allocating twice.
        if s.is_ascii() {
            s.make_ascii_lowercase();
            s
        } else {
            s.to_lowercase()
        }
    }
    pub fn columns(&self) -> &[Column<R>] {
        &self.columns
    }
    pub fn column(&self, id: &str) -> Option<&Column<R>> {
        self.columns.iter().find(|c| c.id == id)
    }
    pub fn total(&self) -> usize {
        self.records.len()
    }
    /// Insertion order, independent of view filters and sorting.
    pub fn records(&self) -> &[R] {
        &self.records
    }
    /// Replace a snapshot with the same IDs in the same order. Validate before publishing.
    pub fn refresh(&mut self, records: Vec<R>) -> Result<(), String> {
        if records.len() != self.total()
            || records
                .iter()
                .zip(&self.records)
                .any(|(a, b)| (self.key)(a) != (self.key)(b))
        {
            return Err("Refresh requires the existing row IDs in insertion order".into());
        }
        self.keys = Self::index_all(&self.columns, &records);
        self.records = records;
        self.reorder();
        Ok(())
    }
    /// Insert a record while retaining the sort and both active filters.
    pub fn insert(&mut self, row: R) -> Result<(), String> {
        let id = (self.key)(&row);
        if id.is_empty() || self.lookup.contains_key(id) {
            return Err(format!("Missing or duplicate row ID {id}"));
        }
        let index = self.records.len();
        self.lookup.insert(id.to_owned(), index);
        self.keys.push(Self::index(&self.columns, &row));
        self.records.push(row);
        self.place(index);
        Ok(())
    }
    pub fn set_filter(&mut self, predicate: impl Fn(&R) -> bool + 'static) {
        self.predicate = Some(Box::new(predicate));
        self.filter();
    }
    pub fn clear_filter(&mut self) {
        self.predicate = None;
        self.filter();
    }
    fn filtered(&self) -> bool {
        self.predicate.is_some() || !self.query.is_empty()
    }
    fn view(&self) -> &[usize] {
        if self.filtered() {
            &self.visible
        } else {
            &self.order
        }
    }
    pub fn len(&self) -> usize {
        self.view().len()
    }
    pub fn is_empty(&self) -> bool {
        self.view().is_empty()
    }
    pub fn get(&self, id: &str) -> Option<&R> {
        self.lookup.get(id).map(|&i| &self.records[i])
    }
    pub fn row(&self, i: usize) -> &R {
        &self.records[self.view()[i]]
    }
    pub fn id(&self, i: usize) -> &str {
        (self.key)(self.row(i))
    }
    /// Use a typed integer key instead of the column comparator for large numeric
    /// datasets. The key defines the order for edits and inserts as well as sorts.
    pub fn set_u32_sort_key(&mut self, id: &str, key: fn(&R) -> u32) -> Result<(), String> {
        let index = self
            .columns
            .iter()
            .position(|c| c.id == id)
            .ok_or("Unknown column")?;
        self.integer_keys[index] = Some(key);
        if self.sort.is_some_and(|(i, _)| i == index) {
            self.reorder();
        }
        Ok(())
    }
    pub fn sort(&mut self, id: &str, descending: bool) -> Result<(), String> {
        let col = self
            .columns
            .iter()
            .position(|c| c.id == id)
            .ok_or("Unknown column")?;
        let previous = self.sort.replace((col, descending));
        if previous == Some((col, !descending)) && self.integer_keys[col].is_none() {
            // Reverse groups without reversing the insertion order of equal values.
            let cmp = &self.columns[col].compare;
            self.order.reverse();
            for tied in self
                .order
                .chunk_by_mut(|&a, &b| cmp(&self.records[a], &self.records[b]).is_eq())
            {
                tied.reverse();
            }
            self.filter();
        } else {
            self.reorder();
        }
        Ok(())
    }
    pub fn reset_order(&mut self) {
        self.sort = None;
        self.reorder()
    }
    // Insertion index breaks ties in either sort direction. The same total order
    // lets edits remove and reinsert one row without sorting the entire dataset.
    fn compare(&self, a: usize, b: usize) -> Ordering {
        if let Some((i, desc)) = self.sort {
            let order = match self.integer_keys[i] {
                Some(key) => key(&self.records[a]).cmp(&key(&self.records[b])),
                None => (self.columns[i].compare)(&self.records[a], &self.records[b]),
            };
            if order != Ordering::Equal {
                return if desc { order.reverse() } else { order };
            }
        }
        a.cmp(&b)
    }
    fn place(&mut self, i: usize) {
        if self.sort.is_some() {
            let at = self.order.partition_point(|&j| self.compare(j, i).is_lt());
            self.order.insert(at, i);
        } else if i == self.order.len() {
            self.order.push(i);
        }
        if self.predicate.is_some() {
            // A host predicate may capture state outside the row.
            self.filter();
        } else if !self.query.is_empty() && self.query.matches(&self.keys[i]) {
            let at = self
                .visible
                .partition_point(|&j| self.compare(j, i).is_lt());
            self.visible.insert(at, i);
        }
    }
    fn reorder(&mut self) {
        if let Some((i, desc)) = self.sort
            && let Some(key) = self.integer_keys[i]
        {
            let keys: Vec<_> = self
                .records
                .iter()
                .map(|row| if desc { !key(row) } else { key(row) })
                .collect();
            radix_order(&keys, &mut self.order);
        } else if let Some((i, desc)) = self.sort {
            let compare = &self.columns[i].compare;
            self.order.sort_unstable_by(|&a, &b| {
                let ord = compare(&self.records[a], &self.records[b]);
                (if desc { ord.reverse() } else { ord }).then(a.cmp(&b))
            });
        } else {
            for (i, index) in self.order.iter_mut().enumerate() {
                *index = i;
            }
        }
        self.filter();
    }
    /// Match every whitespace-separated term anywhere in the row, in any order.
    pub fn search(&mut self, text: &str) {
        self.apply_search(SearchQuery::all_terms(text));
    }

    pub fn apply_search(&mut self, query: SearchQuery) {
        if self.query == query {
            return;
        }
        let narrowing = self.predicate.is_none() && query.narrows(&self.query);
        self.query = query;
        if narrowing {
            self.visible.retain(|&i| self.query.matches(&self.keys[i]));
        } else {
            self.filter();
        }
    }
    fn filter(&mut self) {
        self.visible.clear();
        if !self.filtered() {
            return;
        }
        self.visible.extend(
            self.order
                .iter()
                .copied()
                .filter(|&i| self.query.matches(&self.keys[i]))
                .filter(|&i| self.predicate.as_ref().is_none_or(|f| f(&self.records[i]))),
        );
    }
    /// Edit a copy so invalid writes and accidental identity changes are atomic.
    pub fn edit(&mut self, id: &str, col: &str, text: &str) -> Result<(), String>
    where
        R: Clone,
    {
        let i = *self.lookup.get(id).ok_or("Missing row")?;
        let write = self
            .column(col)
            .and_then(|c| c.write.as_ref())
            .ok_or("Read-only column")?;
        let mut row = self.records[i].clone();
        write(&mut row, text)?;
        if (self.key)(&row) != id {
            return Err("Row identity cannot be changed".into());
        }
        let key = Self::index(&self.columns, &row);
        if self.sort.is_some() {
            let at = self
                .order
                .binary_search_by(|&j| self.compare(j, i))
                .map_err(|_| "Inconsistent row order")?;
            self.order.remove(at);
        }
        if self.predicate.is_none()
            && !self.query.is_empty()
            && let Ok(at) = self.visible.binary_search_by(|&j| self.compare(j, i))
        {
            self.visible.remove(at);
        }
        self.keys[i] = key;
        self.records[i] = row;
        self.place(i);
        Ok(())
    }
    pub fn tsv(&self, columns: &[&str], selected: impl Fn(&str) -> bool) -> String {
        let cols: Vec<_> = columns.iter().filter_map(|id| self.column(id)).collect();
        let mut lines = vec![
            cols.iter()
                .map(|c| c.title.as_str())
                .collect::<Vec<_>>()
                .join("\t"),
        ];
        for i in 0..self.len() {
            if selected(self.id(i)) {
                lines.push(
                    cols.iter()
                        .map(|c| (c.value)(self.row(i)).replace(['\t', '\r', '\n'], " "))
                        .collect::<Vec<_>>()
                        .join("\t"),
                );
            }
        }
        lines.join("\n")
    }
}

// Four stable byte passes on compact keys. Start in insertion order, so equal
// values retain their original order even after sorting other columns.
fn radix_order(keys: &[u32], order: &mut Vec<usize>) {
    let mut scratch = vec![0; keys.len()];
    for (i, v) in order.iter_mut().enumerate() {
        *v = i;
    }
    for shift in [0, 8, 16, 24] {
        let bucket = |k: u32| ((k >> shift) & 255) as usize;
        let mut offsets = [0usize; 256];
        for &k in keys {
            offsets[bucket(k)] += 1;
        }
        let mut next = 0;
        for count in &mut offsets {
            let size = *count;
            *count = next;
            next += size;
        }
        for &i in order.iter() {
            let at = &mut offsets[bucket(keys[i])];
            scratch[*at] = i;
            *at += 1;
        }
        std::mem::swap(order, &mut scratch);
    }
}
