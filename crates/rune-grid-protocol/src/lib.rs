#![forbid(unsafe_code)]
//! Data contracts shared by native Rune, the WASM shell and the server.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const WINDOW: usize = 192;
pub const STEP: usize = 64;
pub const MAX_BATCH: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Text,
    Integer,
    Money,
    Choice,
    Status,
    Signed,
    Percent,
    Ratio,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Field {
    pub key: String,
    pub title: String,
    pub kind: Kind,
    pub editable: bool,
    pub options: Vec<String>,
    pub width: u16,
}
impl Field {
    pub fn numeric(&self) -> bool {
        matches!(
            self.kind,
            Kind::Money | Kind::Integer | Kind::Signed | Kind::Percent | Kind::Ratio
        )
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Schema {
    pub id: String,
    pub name: String,
    pub caption: String,
    pub action: String,
    pub fields: Vec<Field>,
    pub metric: String,
}
impl Schema {
    pub fn field(&self, key: &str) -> Option<&Field> {
        self.fields.iter().find(|f| f.key == key)
    }
    pub fn validate(&self, q: &Query) -> Result<(), &'static str> {
        if q.dataset != self.id
            || q.search.len() > 128
            || q.sort.len() > self.fields.len()
            || q.filters.len() > 16
            || q.offset > 100_000_000
        {
            return Err("Invalid query limits");
        }
        let mut seen = BTreeSet::new();
        for s in &q.sort {
            if !seen.insert(&s.key) || self.field(&s.key).is_none() {
                return Err("Unknown or duplicate sort field");
            }
        }
        for f in &q.filters {
            let col = self.field(&f.key).ok_or("Unknown filter field")?;
            if f.values.is_empty()
                || f.values.len() > 40
                || f.values.iter().any(|v| v.len() > 150)
                || (f.op != Operator::In && f.values.len() != 1)
            {
                return Err("Invalid filter values");
            }
            if col.numeric() && f.values.iter().any(|v| v.parse::<i64>().is_err()) {
                return Err("Use integers or minor currency units");
            }
            if col.numeric() && matches!(f.op, Operator::Contains | Operator::Starts) {
                return Err("Use a numeric comparison");
            }
        }
        if let Some(key) = &q.group
            && !self
                .field(key)
                .is_some_and(|c| !c.numeric() && c.key != "id")
        {
            return Err("Choose a category column");
        }
        if q.expanded
            .as_ref()
            .is_some_and(|v| q.group.is_none() || v.len() > 150)
        {
            return Err("Invalid group");
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Sort {
    pub key: String,
    pub desc: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Operator {
    Eq,
    Ne,
    Contains,
    Starts,
    Gte,
    Lte,
    In,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Filter {
    pub key: String,
    pub op: Operator,
    pub values: Vec<String>,
}
#[derive(Default, Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Query {
    pub dataset: String,
    pub search: String,
    /// Match a single contiguous phrase instead of requiring each term separately.
    pub phrase: bool,
    pub sort: Vec<Sort>,
    pub filters: Vec<Filter>,
    pub group: Option<String>,
    pub expanded: Option<String>,
    pub offset: usize,
    pub summary: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    pub id: String,
    pub version: i32,
    pub values: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bucket {
    pub label: String,
    pub count: usize,
    pub total: i64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Summary {
    pub count: usize,
    pub total: i64,
    pub buckets: Vec<Bucket>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Page {
    pub offset: usize,
    pub rows: Vec<Record>,
    pub revision: i64,
    pub summary: Option<Summary>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    pub id: String,
    pub version: i32,
    pub values: BTreeMap<String, String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub dataset: String,
    pub changes: Vec<Change>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Revision {
    pub dataset: String,
    pub revision: i64,
}

/// Keep one block of overscan above and below the viewport, including at the last record.
pub fn window_start(index: usize, total: usize) -> usize {
    (index / STEP * STEP)
        .saturating_sub(STEP)
        .min(total.saturating_sub(WINDOW))
}

/// A scaled integer round-trips without a float, including i64::MIN.
pub fn fixed(value: i64) -> String {
    let abs = value.unsigned_abs();
    format!(
        "{}{}.{:02}",
        if value < 0 { "-" } else { "" },
        abs / 100,
        abs % 100
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_cover_all_boundaries() {
        for n in [0usize, 1, 120, 192, 193, 1_000_000] {
            for i in [0, 1, 63, 64, 127, 128, n / 2, n.saturating_sub(1)] {
                let k = window_start(i, n);
                assert!(k <= i && (i >= n || i < k + WINDOW));
                assert!(k <= n.saturating_sub(WINDOW));
            }
        }
    }
    #[test]
    fn exact_amounts() {
        assert_eq!(fixed(-5), "-0.05");
        assert_eq!(fixed(i64::MIN), "-92233720368547758.08");
    }
}
