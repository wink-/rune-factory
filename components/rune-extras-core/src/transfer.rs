//! Dual-list transfer picker model with independent search, multi-select, locks, reordering, and undo/redo.
use crate::SearchQuery;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferItem {
    pub id: String,
    pub label: String,
    pub detail: String,
    pub locked: bool,
}

impl TransferItem {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            detail: String::new(),
            locked: false,
        }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = detail.into();
        self
    }

    pub fn locked(mut self, locked: bool) -> Self {
        self.locked = locked;
        self
    }

    fn matches(&self, query: &SearchQuery) -> bool {
        if query.is_empty() {
            return true;
        }
        let blob = format!("{}\0{}\0{}", self.id, self.label, self.detail).to_lowercase();
        query.matches(&blob)
    }
}

#[derive(Clone, Debug)]
struct Snapshot {
    available: Vec<String>,
    assigned: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Transfer {
    items: HashMap<String, TransferItem>,
    available: Vec<String>,
    assigned: Vec<String>,
    selected_available: HashSet<String>,
    selected_assigned: HashSet<String>,
    available_query: String,
    available_parsed: SearchQuery,
    assigned_query: String,
    assigned_parsed: SearchQuery,
    max_assigned: Option<usize>,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
}

impl Transfer {
    pub fn new(
        items: Vec<TransferItem>,
        assigned_ids: Vec<String>,
        max_assigned: Option<usize>,
    ) -> Result<Self, String> {
        if items.is_empty() {
            return Err("Provide at least one item".into());
        }
        if max_assigned == Some(0) {
            return Err("max_assigned must be at least 1".into());
        }
        let mut map = HashMap::with_capacity(items.len());
        let mut order = Vec::with_capacity(items.len());
        for item in items {
            if item.id.trim().is_empty() || item.label.trim().is_empty() {
                return Err("Transfer item ID and label cannot be blank".into());
            }
            if map.contains_key(&item.id) {
                return Err(format!("Duplicate transfer item {}", item.id));
            }
            order.push(item.id.clone());
            map.insert(item.id.clone(), item);
        }
        let mut assigned_set = HashSet::new();
        let mut assigned = Vec::new();
        for id in assigned_ids {
            if !map.contains_key(&id) {
                return Err(format!("Unknown assigned item {id}"));
            }
            if !assigned_set.insert(id.clone()) {
                return Err(format!("Duplicate assigned item {id}"));
            }
            assigned.push(id);
        }
        if let Some(max) = max_assigned
            && assigned.len() > max
        {
            return Err(format!("Assigned count exceeds limit ({max})"));
        }
        let available = order
            .into_iter()
            .filter(|id| !assigned_set.contains(id))
            .collect();
        Ok(Self {
            items: map,
            available,
            assigned,
            selected_available: HashSet::new(),
            selected_assigned: HashSet::new(),
            available_query: String::new(),
            available_parsed: SearchQuery::default(),
            assigned_query: String::new(),
            assigned_parsed: SearchQuery::default(),
            max_assigned,
            undo: Vec::new(),
            redo: Vec::new(),
        })
    }

    pub fn max_assigned(&self) -> Option<usize> {
        self.max_assigned
    }

    pub fn available_query(&self) -> &str {
        &self.available_query
    }

    pub fn assigned_query(&self) -> &str {
        &self.assigned_query
    }

    pub fn set_available_query(&mut self, query: &str) {
        self.available_query = query.to_owned();
        self.available_parsed = SearchQuery::all_terms(query);
    }

    pub fn set_assigned_query(&mut self, query: &str) {
        self.assigned_query = query.to_owned();
        self.assigned_parsed = SearchQuery::all_terms(query);
    }

    pub fn available(&self) -> Vec<&TransferItem> {
        self.available
            .iter()
            .filter_map(|id| self.items.get(id))
            .filter(|item| item.matches(&self.available_parsed))
            .collect()
    }

    pub fn assigned(&self) -> Vec<&TransferItem> {
        self.assigned
            .iter()
            .filter_map(|id| self.items.get(id))
            .filter(|item| item.matches(&self.assigned_parsed))
            .collect()
    }

    pub fn all_available_count(&self) -> usize {
        self.available.len()
    }

    pub fn all_assigned_count(&self) -> usize {
        self.assigned.len()
    }

    pub fn assigned_ids(&self) -> &[String] {
        &self.assigned
    }

    pub fn is_available_selected(&self, id: &str) -> bool {
        self.selected_available.contains(id)
    }

    pub fn is_assigned_selected(&self, id: &str) -> bool {
        self.selected_assigned.contains(id)
    }

    /// A filter hides items without dropping their selection, but Add and Remove act
    /// on visible selected items only. These counts match what those buttons move.
    pub fn selected_available_count(&self) -> usize {
        self.available()
            .iter()
            .filter(|i| self.selected_available.contains(&i.id))
            .count()
    }

    pub fn selected_assigned_count(&self) -> usize {
        self.assigned()
            .iter()
            .filter(|i| self.selected_assigned.contains(&i.id))
            .count()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Toggle selection even when the pane filter hides the item. The selection is kept
    /// until the item is visible again; bulk actions still move visible selected items only.
    pub fn toggle_available(&mut self, id: &str) {
        if !self.available.iter().any(|x| x == id) {
            return;
        }
        if !self.selected_available.remove(id) {
            self.selected_available.insert(id.to_owned());
        }
    }

    /// Toggle selection even when the pane filter hides the item. The selection is kept
    /// until the item is visible again; bulk actions still move visible selected items only.
    pub fn toggle_assigned(&mut self, id: &str) {
        if !self.assigned.iter().any(|x| x == id) {
            return;
        }
        if !self.selected_assigned.remove(id) {
            self.selected_assigned.insert(id.to_owned());
        }
    }

    pub fn select_all_available(&mut self) {
        let ids: Vec<String> = self.available().into_iter().map(|i| i.id.clone()).collect();
        self.selected_available.extend(ids);
    }

    pub fn select_all_assigned(&mut self) {
        let ids: Vec<String> = self.assigned().into_iter().map(|i| i.id.clone()).collect();
        self.selected_assigned.extend(ids);
    }

    pub fn clear_selection(&mut self) {
        self.selected_available.clear();
        self.selected_assigned.clear();
    }

    fn record_undo(&mut self) {
        self.undo.push(Snapshot {
            available: self.available.clone(),
            assigned: self.assigned.clone(),
        });
        self.redo.clear();
    }

    fn assign_ids(&mut self, moving: Vec<String>) -> Result<usize, String> {
        if moving.is_empty() {
            return Err("Select at least one available item".into());
        }
        if let Some(max) = self.max_assigned
            && self.assigned.len() + moving.len() > max
        {
            let slots = max.saturating_sub(self.assigned.len());
            return Err(format!(
                "Limit is {max} assigned items ({slots} slot{} left)",
                if slots == 1 { "" } else { "s" }
            ));
        }
        self.record_undo();
        let set: HashSet<&str> = moving.iter().map(String::as_str).collect();
        self.available.retain(|id| !set.contains(id.as_str()));
        for id in &moving {
            self.selected_available.remove(id);
            self.assigned.push(id.clone());
        }
        Ok(moving.len())
    }

    /// Move the selected items that pass the current filter. A selected item hidden by
    /// the filter keeps its selection and waits until it is visible again.
    pub fn assign_selected(&mut self) -> Result<usize, String> {
        let moving: Vec<String> = self
            .available()
            .into_iter()
            .filter(|i| self.selected_available.contains(&i.id))
            .map(|i| i.id.clone())
            .collect();
        self.assign_ids(moving)
    }

    pub fn assign_all_visible(&mut self) -> Result<usize, String> {
        let moving: Vec<String> = self.available().into_iter().map(|i| i.id.clone()).collect();
        self.assign_ids(moving)
    }

    fn remove_ids(&mut self, candidates: Vec<String>) -> Result<usize, String> {
        if candidates.is_empty() {
            return Err("Select at least one assigned item".into());
        }
        let movable: Vec<String> = candidates
            .into_iter()
            .filter(|id| self.items.get(id).is_some_and(|item| !item.locked))
            .collect();
        if movable.is_empty() {
            return Err("Locked items cannot be removed".into());
        }
        self.record_undo();
        let set: HashSet<&str> = movable.iter().map(String::as_str).collect();
        self.assigned.retain(|id| !set.contains(id.as_str()));
        for id in &movable {
            self.selected_assigned.remove(id);
            self.available.push(id.clone());
        }
        Ok(movable.len())
    }

    /// Return the selected items that pass the current filter. Locked items stay assigned.
    pub fn remove_selected(&mut self) -> Result<usize, String> {
        let candidates: Vec<String> = self
            .assigned()
            .into_iter()
            .filter(|i| self.selected_assigned.contains(&i.id))
            .map(|i| i.id.clone())
            .collect();
        self.remove_ids(candidates)
    }

    pub fn remove_all_visible(&mut self) -> Result<usize, String> {
        let candidates: Vec<String> = self.assigned().into_iter().map(|i| i.id.clone()).collect();
        self.remove_ids(candidates)
    }

    /// Move an assigned item up or down among the items shown by the current filter. An
    /// item hidden by the filter cannot be moved, and the moved item passes its nearest
    /// visible neighbor. Returns false at the visible edge, for a hidden item or for zero.
    pub fn move_assigned(&mut self, id: &str, delta: isize) -> bool {
        if delta == 0 {
            return false;
        }
        let Some(pos) = self.assigned.iter().position(|x| x == id) else {
            return false;
        };
        let shown: Vec<usize> = self
            .assigned
            .iter()
            .enumerate()
            .filter(|(_, id)| {
                self.items
                    .get(id.as_str())
                    .is_some_and(|item| item.matches(&self.assigned_parsed))
            })
            .map(|(i, _)| i)
            .collect();
        let Some(local) = shown.iter().position(|&i| i == pos) else {
            return false;
        };
        let target_local = local as isize + delta;
        if target_local < 0 || target_local as usize >= shown.len() {
            return false;
        }
        self.record_undo();
        crate::move_past(&mut self.assigned, pos, shown[target_local as usize]);
        true
    }

    pub fn undo(&mut self) -> bool {
        let Some(prev) = self.undo.pop() else {
            return false;
        };
        self.redo.push(Snapshot {
            available: std::mem::replace(&mut self.available, prev.available),
            assigned: std::mem::replace(&mut self.assigned, prev.assigned),
        });
        self.selected_available.clear();
        self.selected_assigned.clear();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(Snapshot {
            available: std::mem::replace(&mut self.available, next.available),
            assigned: std::mem::replace(&mut self.assigned, next.assigned),
        });
        self.selected_available.clear();
        self.selected_assigned.clear();
        true
    }
}
