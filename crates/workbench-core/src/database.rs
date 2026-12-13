//! Read-only SQLite exploration. A fresh connection per request keeps sessions independent.
use rusqlite::{
    Batch, Connection, OpenFlags,
    fallible_iterator::FallibleIterator,
    hooks::{AuthAction, AuthContext, Authorization},
    limits::Limit,
    types::ValueRef,
};
use std::{
    cmp::Ordering,
    path::Path,
    time::{Duration, Instant},
};

pub const DEFAULT_SQL: &str =
    "SELECT id, customer, city, items, total, status FROM orders ORDER BY id DESC";
pub const SUMMARY: &str = "SELECT city, COUNT(*) AS orders, SUM(items) AS items, SUM(total) AS revenue FROM orders GROUP BY city";
const CAP: usize = 10_000;
#[derive(Clone, Debug)]
pub enum Value {
    Null,
    Integer(i64),
    Decimal(f64),
    Text(String),
}
// Preserve ordering around 2^53 where casting distinct i64 values to f64 creates false ties.
fn compare_numeric(integer: i64, decimal: f64) -> Ordering {
    if decimal >= -(i64::MIN as f64) {
        return Ordering::Less;
    }
    if decimal < i64::MIN as f64 {
        return Ordering::Greater;
    }
    integer
        .cmp(&(decimal as i64))
        .then_with(|| (integer as f64).total_cmp(&decimal))
}
impl Value {
    pub fn display(&self) -> String {
        match self {
            Self::Null => "NULL".into(),
            Self::Integer(n) => n.to_string(),
            Self::Decimal(n) => n.to_string(),
            Self::Text(t) => t.clone(),
        }
    }
    pub fn compare(&self, other: &Self) -> Ordering {
        use Value::*;
        match (self, other) {
            (Null, Null) => Ordering::Equal,
            (Null, _) => Ordering::Less,
            (_, Null) => Ordering::Greater,
            (Integer(a), Integer(b)) => a.cmp(b),
            (Decimal(a), Decimal(b)) => a.total_cmp(b),
            (Integer(a), Decimal(b)) => compare_numeric(*a, *b),
            (Decimal(a), Integer(b)) => compare_numeric(*b, *a).reverse(),
            (Text(a), Text(b)) => a.cmp(b),
            (Text(_), _) => Ordering::Greater,
            (_, Text(_)) => Ordering::Less,
        }
    }
}
#[derive(Debug, Default)]
pub struct Results {
    pub tables: Vec<String>,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Value>>,
    pub capped: bool,
}
pub fn browse(name: &str) -> String {
    format!("SELECT * FROM \"{}\"", name.replace('"', "\"\""))
}
fn fetch(path: &str, sql: &str) -> rusqlite::Result<Results> {
    let db = if path.trim().is_empty() {
        let c = Connection::open_in_memory()?;
        c.execute_batch("CREATE TABLE customers (id INTEGER PRIMARY KEY, name TEXT, city TEXT);
        INSERT INTO customers VALUES(1,'North & Pine','Portland'),(2,'Studio Finch','Boston'),(3,'Lowell Books','Chicago'),(4,'Mesa Works','Austin'),(5,'Linen Press','Seattle'),(6,'Cobalt House','Chicago');
        CREATE TABLE orders (id INTEGER PRIMARY KEY, customer TEXT, city TEXT, items INTEGER, total INTEGER, status TEXT);
        WITH RECURSIVE series(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM series WHERE n<12500)
        INSERT INTO orders SELECT n,name,city,1+n*7%45,12+n*193%2400,
        CASE n%5 WHEN 0 THEN 'Packing' WHEN 1 THEN 'Review' ELSE 'Shipped' END
        FROM series JOIN customers ON customers.id=1+n%6;")?;
        c
    } else {
        Connection::open_with_flags(Path::new(path.trim()), OpenFlags::SQLITE_OPEN_READ_ONLY)?
    };
    db.execute_batch("PRAGMA query_only=ON;PRAGMA trusted_schema=OFF;")?;
    db.busy_timeout(Duration::from_millis(500))?;
    db.set_limit(Limit::SQLITE_LIMIT_LENGTH, 1_000_000)?;
    db.set_limit(Limit::SQLITE_LIMIT_COLUMN, 128)?;
    let start = Instant::now();
    db.progress_handler(1000, Some(move || start.elapsed() > Duration::from_secs(3)));
    db.authorizer(Some(|ctx: AuthContext<'_>| match ctx.action {
        AuthAction::Select | AuthAction::Read { .. } | AuthAction::Recursive => {
            Authorization::Allow
        }
        AuthAction::Function { function_name }
            if !function_name.eq_ignore_ascii_case("load_extension") =>
        {
            Authorization::Allow
        }
        _ => Authorization::Deny,
    }));
    let tables=db.prepare("SELECT name FROM sqlite_schema WHERE type IN ('table','view') AND name NOT LIKE 'sqlite_%' ORDER BY name LIMIT 200")?
        .query_map([],|r|r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
    let mut batch = Batch::new(&db, sql);
    let mut stmt = batch.next()?.ok_or(rusqlite::Error::InvalidQuery)?;
    if batch.next()?.is_some() {
        return Err(rusqlite::Error::MultipleStatement);
    }
    let columns = stmt
        .column_names()
        .into_iter()
        .map(String::from)
        .collect::<Vec<_>>();
    if !stmt.readonly() || columns.is_empty() {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let mut cursor = stmt.query([])?;
    let mut rows = Vec::new();
    let mut capped = false;
    let mut cells = 0;
    while let Some(row) = cursor.next()? {
        if rows.len() >= CAP || cells + columns.len() > 120_000 {
            capped = true;
            break;
        }
        let mut values = Vec::with_capacity(columns.len());
        for i in 0..columns.len() {
            values.push(match row.get_ref(i)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(n) => Value::Integer(n),
                ValueRef::Real(n) => Value::Decimal(n),
                ValueRef::Text(b) => {
                    let end = b.len().min(256);
                    let mut s = String::from_utf8_lossy(&b[..end]).into_owned();
                    if end < b.len() {
                        s.push('…')
                    }
                    Value::Text(s)
                }
                ValueRef::Blob(b) => Value::Text(format!("[{} bytes]", b.len())),
            });
        }
        cells += columns.len();
        rows.push(values);
    }
    Ok(Results {
        tables,
        columns,
        rows,
        capped,
    })
}
pub fn run(path: &str, sql: &str) -> Result<Results, String> {
    fetch(path, sql).map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_user_database_without_writing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sample.sqlite");
        Connection::open(&path).unwrap().execute_batch("CREATE TABLE \"order form\"(qty INTEGER);INSERT INTO \"order form\" VALUES(2),(10);").unwrap();
        let p = path.to_str().unwrap();
        for q in [
            "DELETE FROM \"order form\"",
            "ATTACH ':memory:' AS t",
            "PRAGMA writable_schema=ON",
            "SELECT 1; SELECT 2",
        ] {
            assert!(run(p, q).is_err(), "{q}");
        }
        let r = run(p, &browse("order form")).unwrap();
        assert_eq!(r.rows.len(), 2);
        assert!(r.rows[0][0].compare(&r.rows[1][0]).is_lt());
        assert_eq!(r.tables, ["order form"]);
    }
    #[test]
    fn mixed_numeric_types_and_quoted_semicolons() {
        let data = run(
            "",
            "SELECT ';',9007199254740993,9007199254740992.0; -- one query",
        )
        .unwrap();
        assert!(data.rows[0][1].compare(&data.rows[0][2]).is_gt());
        assert!(compare_numeric(i64::MAX, 2_f64.powi(63)).is_lt());
        assert!(compare_numeric(-1, -1.5).is_gt());
    }
    #[test]
    fn bounded_sample_and_recovery() {
        assert!(run("", "SELECT bogus FROM orders").is_err());
        let r = run("", DEFAULT_SQL).unwrap();
        assert_eq!(r.rows.len(), CAP);
        assert!(r.capped);
        assert_eq!(run("", SUMMARY).unwrap().rows.len(), 5);
        assert!(
            run("", "SELECT id FROM orders WHERE 0")
                .unwrap()
                .rows
                .is_empty()
        );
    }
}
