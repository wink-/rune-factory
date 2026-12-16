//! Runtime schema. The JS adapter packs each row in declared field order.
use rune_extras::{Column, ColumnPersistence, ColumnPreferences, Data, Grid, GridSearchOptions};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

#[derive(Deserialize)]
pub struct Field {
    field: String,
    title: String,
    #[serde(default)]
    numeric: bool,
    #[serde(default)]
    editable: bool,
    #[serde(default)]
    width: f32,
}

#[derive(Clone, Deserialize)]
pub struct Row(String, Vec<Value>);

#[derive(Deserialize)]
pub struct Input {
    pub columns: Vec<Field>,
    rows: Vec<Row>,
    #[serde(default)]
    search: GridSearchOptions,
    #[serde(default)]
    remember: ColumnPersistence,
    #[serde(default)]
    preferences: Option<Value>,
    #[serde(default)]
    pub dark: bool,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub query: String,
}

type Edit = Arc<Mutex<VecDeque<Value>>>;

pub struct Model {
    pub grid: Grid<Row>,
    pub dark: bool,
    pub label: String,
    edit: Edit,
}

fn display(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        _ => v.to_string(),
    }
}

fn column(i: usize, f: Field, edit: Edit) -> Column<Row> {
    let mut column = Column::new(
        f.field.clone(),
        f.title,
        move |row: &Row| display(&row.1[i]),
        move |a, b| {
            let (x, y) = (&a.1[i], &b.1[i]);
            if f.numeric {
                x.as_f64()
                    .partial_cmp(&y.as_f64())
                    .unwrap_or(std::cmp::Ordering::Equal)
            } else {
                x.as_str().cmp(&y.as_str())
            }
        },
    )
    .width(f.width);
    if f.numeric {
        column = column.numeric();
    }
    if f.editable {
        column = column.editable(move |row, text| {
            let value = if f.numeric {
                let n = text
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite())
                    .ok_or("Enter a finite number")?;
                if n.fract() == 0. && n.abs() <= 9_007_199_254_740_991. {
                    json!(n as i64)
                } else {
                    json!(n)
                }
            } else {
                Value::String(text.into())
            };
            edit.lock().expect("edit channel").push_back(json!({
                "id":row.0, "field":f.field, "oldValue":row.1[i], "value":value
            }));
            row.1[i] = value;
            Ok(())
        });
    }
    column
}

impl Model {
    pub fn new(input: Input) -> Result<Self, String> {
        let edit = Edit::default();
        for Row(_, cells) in &input.rows {
            if cells.len() != input.columns.len()
                || cells.iter().zip(&input.columns).any(|(v, f)| {
                    !v.is_null()
                        && if f.numeric {
                            !v.is_number()
                        } else {
                            !v.is_string()
                        }
                })
            {
                return Err("Row values must match the column types".into());
            }
        }
        let columns = input
            .columns
            .into_iter()
            .enumerate()
            .map(|(i, f)| column(i, f, edit.clone()))
            .collect();
        let data = Data::new(input.rows, |row| &row.0, columns)?;
        let mut grid = Grid::new("grid", data)
            .with_search_options(input.search)
            .with_column_persistence(input.remember);
        if let Some(raw) = input.preferences
            && let Ok(saved) = serde_json::from_value::<ColumnPreferences>(raw)
        {
            // A removed column invalidates the snapshot. Start with the new schema.
            let _ = grid.restore_columns(&saved);
        }
        grid.search(&input.query);
        Ok(Self {
            grid,
            dark: input.dark,
            label: input.label,
            edit,
        })
    }

    pub fn take_edits(&self) -> Vec<Value> {
        let mut edits = self.edit.lock().expect("edit channel");
        edits.drain(..).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn input() -> Input {
        serde_json::from_value(json!({
            "columns":[{"field":"name","title":"Client"},{"field":"count","title":"Count","numeric":true,"editable":true}],
            "rows":[["a",["Aster Office",42]],["b",["Portland",5]]]
        })).unwrap()
    }

    #[test]
    fn editing_sorts_and_publishes_typed_values_once() {
        let mut m = Model::new(input()).unwrap();
        assert!(!m.dark && m.label.is_empty());
        m.grid.sort("count", false).unwrap();
        assert_eq!(m.grid.data().id(0), "b");
        assert!(m.grid.begin_edit("a", "count"));
        assert!(m.grid.submit_edit("NaN").is_err());
        assert!(m.take_edits().is_empty());
        m.grid.submit_edit("2").unwrap();
        assert_eq!(m.grid.data().id(0), "a");
        assert_eq!(
            m.take_edits(),
            vec![json!({"field":"count","id":"a","oldValue":42,"value":2})]
        );
        assert!(m.take_edits().is_empty());
        m.grid.search("off 2");
        assert_eq!(m.grid.data().len(), 1);
    }

    #[test]
    fn multiple_edits_are_queued_without_loss() {
        let mut m = Model::new(input()).unwrap();
        assert!(m.grid.begin_edit("a", "count"));
        m.grid.submit_edit("1").unwrap();
        assert!(m.grid.begin_edit("b", "count"));
        m.grid.submit_edit("2").unwrap();
        let edits = m.take_edits();
        assert_eq!(edits.len(), 2);
        assert_eq!(edits[0]["id"], "a");
        assert_eq!(edits[0]["value"], json!(1));
        assert_eq!(edits[1]["id"], "b");
        assert_eq!(edits[1]["value"], json!(2));
        assert!(m.take_edits().is_empty());
    }

    #[test]
    fn rejects_inconsistent_snapshots() {
        let mut data = input();
        data.rows[0].1[1] = json!("3");
        assert!(Model::new(data).is_err());
        let mut data = input();
        data.rows[1].0 = "a".into();
        assert!(Model::new(data).is_err());
        let mut data = input();
        data.columns[0].field = "count".into();
        assert!(Model::new(data).is_err());
    }
}
