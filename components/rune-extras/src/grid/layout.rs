//! User preferences contain column IDs and explicit width overrides only.
//! Full, explicitly saved layouts additionally include sort, pin and search options.
use super::{Grid, GridSearchOptions, SortDir};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct GridLayout {
    pub order: Vec<String>,
    pub hidden: Vec<String>,
    pub widths: Vec<(String, f32)>,
    pub sort: Option<(String, bool)>,
    pub pin_first: bool,
    #[serde(default)]
    pub search_options: GridSearchOptions,
}

/// Which changes the host should remember between sessions. Off still allows
/// temporary adjustments and explicit Save view / Load view operations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColumnPersistence {
    pub widths: bool,
    pub order: bool,
    pub hidden: bool,
}

impl ColumnPersistence {
    pub const ALL: Self = Self {
        widths: true,
        order: true,
        hidden: true,
    };
    pub const NONE: Self = Self {
        widths: false,
        order: false,
        hidden: false,
    };
}
impl Default for ColumnPersistence {
    fn default() -> Self {
        Self::ALL
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColumnPreferences {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub widths: Vec<(String, f32)>,
}
impl ColumnPreferences {
    pub fn is_empty(&self) -> bool {
        self.order.is_empty() && self.hidden.is_empty() && self.widths.is_empty()
    }
}

impl<R: Clone + 'static> Grid<R> {
    pub fn with_column_persistence(mut self, settings: ColumnPersistence) -> Self {
        self.persistence = settings;
        self
    }

    pub fn column_persistence(&self) -> ColumnPersistence {
        self.persistence
    }

    fn hidden_columns(&self) -> impl Iterator<Item = &str> {
        self.data
            .columns()
            .iter()
            .map(|c| c.id.as_str())
            .filter(|id| self.table.is_column_hidden(id))
    }

    fn resized_columns(&self) -> impl Iterator<Item = (&str, f32)> {
        self.data
            .columns()
            .iter()
            .filter_map(|c| self.table.column_width(&c.id).map(|w| (c.id.as_str(), w)))
    }

    fn capture_columns(&self, settings: ColumnPersistence) -> ColumnPreferences {
        let mut prefs = ColumnPreferences::default();
        if settings.order {
            prefs.order = self.table.column_order().to_vec();
        }
        if settings.hidden {
            prefs.hidden = self.hidden_columns().map(String::from).collect();
        }
        if settings.widths {
            prefs.widths = self
                .resized_columns()
                .map(|(id, w)| (id.into(), w))
                .collect();
        }
        prefs
    }

    /// Store this snapshot under a stable key scoped to the grid and user.
    pub fn column_preferences(&self) -> ColumnPreferences {
        self.capture_columns(self.persistence)
    }

    /// Compare without allocating or serializing on every frame.
    pub fn columns_changed(&self, saved: &ColumnPreferences) -> bool {
        (self.persistence.order && self.table.column_order() != saved.order)
            || (self.persistence.hidden
                && self
                    .hidden_columns()
                    .ne(saved.hidden.iter().map(String::as_str)))
            || (self.persistence.widths
                && self
                    .resized_columns()
                    .ne(saved.widths.iter().map(|(id, w)| (id.as_str(), *w))))
    }

    pub(super) fn has_column_changes(&self) -> bool {
        !self.table.column_order().is_empty()
            || self.hidden_columns().next().is_some()
            || self.resized_columns().next().is_some()
    }

    /// Restore declared widths and order and show every column. Keep sort,
    /// search, selection, pinning and row data unchanged.
    pub fn reset_columns(&mut self) {
        self.apply_columns(&[], &[], &[], ColumnPersistence::ALL);
    }

    fn validate_columns(
        &self,
        order: &[String],
        hidden: &[String],
        widths: &[(String, f32)],
    ) -> Result<(), String> {
        let mut seen = HashSet::new();
        for ids in [order, hidden] {
            seen.clear();
            if ids
                .iter()
                .any(|id| self.data.column(id).is_none() || !seen.insert(id))
            {
                return Err("Layout does not match the grid schema".into());
            }
        }
        seen.clear();
        if hidden.len() >= self.data.columns().len()
            || widths.iter().any(|(id, w)| {
                !seen.insert(id)
                    || self.data.column(id).is_none()
                    || !w.is_finite()
                    || !(1.0..=10000.0).contains(w)
            })
        {
            return Err("Layout does not match the grid schema".into());
        }
        Ok(())
    }

    fn apply_columns(
        &mut self,
        order: &[String],
        hidden: &[String],
        widths: &[(String, f32)],
        settings: ColumnPersistence,
    ) {
        if settings.order {
            self.table.set_column_order(order.iter().cloned());
        }
        if settings.hidden {
            for c in self.data.columns() {
                self.table.show_column(&c.id);
            }
            for id in hidden {
                self.table.hide_column(id);
            }
        }
        if settings.widths {
            for c in self.data.columns() {
                self.table.reset_column_width(&c.id);
            }
            for (id, w) in widths {
                self.table.set_column_width(id, *w);
            }
        }
    }

    /// Apply only the enabled preferences, validating the entire change first.
    pub fn restore_columns(&mut self, prefs: &ColumnPreferences) -> Result<(), String> {
        let policy = self.persistence;
        if policy == ColumnPersistence::NONE {
            return Ok(());
        }
        let order = if policy.order {
            prefs.order.as_slice()
        } else {
            &[]
        };
        let hidden = if policy.hidden {
            prefs.hidden.as_slice()
        } else {
            &[]
        };
        let widths = if policy.widths {
            prefs.widths.as_slice()
        } else {
            &[]
        };
        self.validate_columns(order, hidden, widths)?;
        if self
            .draft
            .as_ref()
            .is_some_and(|d| hidden.contains(&d.column))
        {
            return Err("Save or cancel the active edit before hiding its column".into());
        }
        if self
            .table
            .sort()
            .is_some_and(|(key, _)| hidden.iter().any(|id| id == key))
        {
            self.table.clear_sort();
            self.data.reset_order();
        }
        self.apply_columns(order, hidden, widths, policy);
        Ok(())
    }

    pub fn layout(&self) -> GridLayout {
        let ColumnPreferences {
            order,
            hidden,
            widths,
        } = self.capture_columns(ColumnPersistence::ALL);
        GridLayout {
            order,
            hidden,
            widths,
            sort: self
                .table
                .sort()
                .map(|(id, d)| (id.into(), d == SortDir::Descending)),
            pin_first: self.pin,
            search_options: self.search_options,
        }
    }

    /// Reject stale IDs and layouts with no visible columns before changing the grid.
    pub fn restore(&mut self, l: &GridLayout) -> Result<(), String> {
        self.validate_columns(&l.order, &l.hidden, &l.widths)?;
        if l.sort
            .as_ref()
            .is_some_and(|(id, _)| self.data.column(id).is_none() || l.hidden.contains(id))
        {
            return Err("Layout does not match the grid schema".into());
        }
        self.draft = None;
        self.message.clear();
        self.pin = l.pin_first;
        self.set_search_options(l.search_options);
        self.apply_columns(&l.order, &l.hidden, &l.widths, ColumnPersistence::ALL);
        if let Some((id, desc)) = &l.sort {
            self.sort(id, *desc)?
        } else {
            self.table.clear_sort();
            self.data.reset_order();
        }
        Ok(())
    }
}
