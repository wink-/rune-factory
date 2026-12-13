use crate::api::{Error, Result, access};
use axum::{Json, extract::Query, http::HeaderMap};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::QueryBuilder;

pub const FIELDS: &str = "id,client,destination,service AS mode,status,units,cents,version";
const PAGE: usize = 100;
#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Filter {
    q: String,
    sort: String,
    desc: bool,
    after: String,
    group: String,
    value: String,
}

fn dimension(id: &str) -> Result<&'static str> {
    match id {
        "status" => Ok("status"),
        "mode" => Ok("service"),
        "city" => Ok("destination"),
        _ => Err(Error::Invalid("Unknown grouping column")),
    }
}

impl Filter {
    fn field(&self) -> Result<&'static str> {
        match self.sort.as_str() {
            "" | "id" => Ok("id"),
            "client" => Ok("client"),
            "units" => Ok("units"),
            "charge" => Ok("cents"),
            other => dimension(other),
        }
    }
    fn conditions(
        &self,
        sql: &mut QueryBuilder<'_, sqlx::Postgres>,
        include_group: bool,
    ) -> Result<()> {
        if self.q.len() > 160 || self.after.len() > 96 || self.value.len() > 128 {
            return Err(Error::Invalid("Filter or cursor too long"));
        }
        sql.push(" WHERE true");
        let q = self.q.trim();
        if !q.is_empty() {
            if q.len() == 9
                && q.get(..3).is_some_and(|p| p.eq_ignore_ascii_case("SH-"))
                && q[3..].bytes().all(|b| b.is_ascii_digit())
            {
                sql.push(" AND id=").push_bind(q.to_ascii_uppercase());
            } else {
                let escaped = q
                    .to_lowercase()
                    .replace('!', "!!")
                    .replace('%', "!%")
                    .replace('_', "!_");
                sql.push(" AND searchable LIKE ")
                    .push_bind(format!("%{escaped}%"))
                    .push(" ESCAPE '!'");
            }
        }
        if include_group && !self.value.is_empty() {
            sql.push(" AND ")
                .push(dimension(&self.group)?)
                .push("=")
                .push_bind(self.value.clone());
        }
        Ok(())
    }
}

pub async fn page(headers: HeaderMap, Query(f): Query<Filter>) -> Result<Json<Value>> {
    let access = access(&headers).await?;
    let field = f.field()?;
    let dir = if f.desc { " DESC" } else { " ASC" };
    let mut tx = access.db.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    let rev: i64 = sqlx::query_scalar("SELECT revision FROM dispatch_state")
        .fetch_one(&mut *tx)
        .await?;
    let mut sql = QueryBuilder::new(format!(
        "SELECT row_to_json(m) FROM (SELECT {FIELDS} FROM dispatch_shipments"
    ));
    f.conditions(&mut sql, true)?;
    if !f.after.is_empty() {
        let op = if f.desc { " < " } else { " > " };
        if field == "id" {
            sql.push(" AND id").push(op).push_bind(f.after);
        } else {
            sql.push(format!(
                " AND ({field},id){op}(SELECT {field},id FROM dispatch_shipments WHERE id="
            ))
            .push_bind(f.after)
            .push(")");
        }
    }
    sql.push(format!(" ORDER BY {field}{dir}"));
    if field != "id" {
        sql.push(format!(",id{dir}"));
    }
    sql.push(format!(" LIMIT {}) m", PAGE + 1));
    let mut rows: Vec<Value> = sql.build_query_scalar().fetch_all(&mut *tx).await?;
    tx.commit().await?;
    let more = rows.len() > PAGE;
    rows.truncate(PAGE);
    let next = if more {
        rows.last().and_then(|r| r["id"].as_str())
    } else {
        None
    };
    Ok(Json(
        json!({"rows":rows,"next":next,"revision":rev,"editor":access.edit}),
    ))
}

pub async fn groups(headers: HeaderMap, Query(f): Query<Filter>) -> Result<Json<Value>> {
    let db = access(&headers).await?.db;
    let field = dimension(&f.group)?;
    let mut sql = QueryBuilder::new(format!(
        "SELECT row_to_json(g) FROM (SELECT {field} AS label, count(*) AS shipments, sum(units) AS units, sum(cents) AS cents FROM dispatch_shipments"
    ));
    f.conditions(&mut sql, false)?;
    sql.push(format!(" GROUP BY {field} ORDER BY {field}) g"));
    let groups: Vec<Value> = sql.build_query_scalar().fetch_all(db).await?;
    Ok(Json(json!(groups)))
}
