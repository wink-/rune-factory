use super::*;
pub(crate) type Sql = QueryBuilder<'static, Postgres>;
fn bind(sql: &mut Sql, col: &Field, value: &str) {
    if col.numeric() {
        sql.push_bind(value.parse::<i64>().expect("validated number"));
    } else {
        sql.push_bind(value.to_owned());
    }
}

fn push_term(sql: &mut QueryBuilder<'_, Postgres>, term: &str) {
    let escaped = term
        .to_lowercase()
        .replace('!', "!!")
        .replace('%', "!%")
        .replace('_', "!_");
    sql.push(" AND searchable LIKE ")
        .push_bind(format!("%{escaped}%"))
        .push(" ESCAPE '!'");
}

/// Require every literal term in the lowercase search index.
pub fn push_search(sql: &mut QueryBuilder<'_, Postgres>, search: &str) {
    for term in search.split_whitespace() {
        push_term(sql, term);
    }
}

/// The shipment index uses spaces between fields. Check phrase boundaries
/// after the indexed predicate so a match always belongs to one visible value.
pub fn push_shipment_search(sql: &mut QueryBuilder<'_, Postgres>, search: &str, phrase: bool) {
    let search = search.trim();
    if !phrase {
        push_search(sql, search);
    } else if !search.is_empty() {
        push_term(sql, search);
        if search.contains(' ') {
            sql.push(" AND strpos(lower(concat_ws(chr(9),id,client,destination,service,status,units,cents)),")
                .push_bind(search.to_lowercase()).push(")>0");
        }
    }
}

pub(crate) fn conditions(sql: &mut Sql, user: &Access, src: &Source, q: &Query, expanded: bool) {
    sql.push(" FROM (SELECT version");
    for col in &src.schema.fields {
        let key = &col.key;
        if let Some(expr) = src.expressions.get(key) {
            sql.push(format!(",{expr} AS {key}"));
        } else {
            sql.push(format!(",{key}"));
        }
    }
    if src.shipments {
        sql.push(",searchable FROM dispatch_shipments");
    } else {
        sql.push(",lower(concat_ws(chr(9),id,label,category,owner,stage,qty,cents,base)) AS searchable FROM grid_records WHERE tenant=")
        .push_bind(user.tenant.clone()).push(" AND dataset=").push_bind(q.dataset.clone());
    }
    sql.push(") AS records WHERE true");
    if src.shipments {
        push_shipment_search(sql, &q.search, q.phrase);
    } else if q.phrase {
        if !q.search.trim().is_empty() {
            push_term(sql, q.search.trim());
        }
    } else {
        push_search(sql, &q.search);
    }
    for rule in &q.filters {
        let col = src.schema.field(&rule.key).expect("validated column");
        let key = &col.key;
        sql.push(" AND ");
        match rule.op {
            Operator::Contains | Operator::Starts => {
                if rule.op == Operator::Contains {
                    sql.push("strpos(lower(")
                        .push(key)
                        .push("),lower(")
                        .push_bind(rule.values[0].clone())
                        .push("))>0");
                } else {
                    sql.push("starts_with(lower(")
                        .push(key)
                        .push("),lower(")
                        .push_bind(rule.values[0].clone())
                        .push("))");
                }
            }
            Operator::In => {
                sql.push(key).push(" IN (");
                for (i, v) in rule.values.iter().enumerate() {
                    if i > 0 {
                        sql.push(",");
                    }
                    bind(sql, col, v);
                }
                sql.push(")");
            }
            _ => {
                let op = match rule.op {
                    Operator::Eq => "=",
                    Operator::Ne => "<>",
                    Operator::Gte => ">=",
                    Operator::Lte => "<=",
                    _ => unreachable!(),
                };
                sql.push(key).push(op);
                bind(sql, col, &rule.values[0]);
            }
        }
    }
    if expanded && let (Some(key), Some(label)) = (&q.group, &q.expanded) {
        sql.push(" AND ")
            .push(key)
            .push("=")
            .push_bind(label.clone());
    }
}
pub(crate) fn rows(user: &Access, src: &Source, q: &Query, window: bool) -> Sql {
    let fields = src
        .schema
        .fields
        .iter()
        .map(|f| format!("{}::text", f.key))
        .collect::<Vec<_>>()
        .join(",");
    let mut sql = Sql::new(format!("SELECT id,version,ARRAY[{fields}]"));
    conditions(&mut sql, user, src, q, true);
    sql.push(" ORDER BY ");
    for (i, s) in q.sort.iter().enumerate() {
        if i > 0 {
            sql.push(",");
        }
        sql.push(&s.key).push(if s.desc { " DESC" } else { " ASC" });
    }
    if !q.sort.iter().any(|s| s.key == "id") {
        if !q.sort.is_empty() {
            sql.push(",");
        }
        sql.push(if q.sort.first().is_some_and(|s| s.desc) {
            "id DESC"
        } else {
            "id ASC"
        });
    }
    if window {
        sql.push(format!(" LIMIT {WINDOW} OFFSET "))
            .push_bind(q.offset as i64);
    }
    sql
}
pub(crate) async fn revision(
    conn: &mut sqlx::PgConnection,
    user: &Access,
    src: &Source,
) -> Result<i64> {
    if src.shipments {
        return Ok(sqlx::query_scalar("SELECT revision FROM dispatch_state")
            .fetch_one(conn)
            .await?);
    }
    Ok(
        sqlx::query_scalar("SELECT revision FROM grid_revisions WHERE tenant=$1 AND dataset=$2")
            .bind(&user.tenant)
            .bind(&src.schema.id)
            .fetch_optional(conn)
            .await?
            .unwrap_or(0),
    )
}
async fn summary(
    tx: &mut sqlx::PgConnection,
    user: &Access,
    src: &Source,
    q: &Query,
) -> Result<Summary> {
    let metric = &src.schema.metric;
    let aggregate = format!("count(*),coalesce(sum({metric}),0)::bigint");
    if let Some(key) = &q.group {
        let mut sql = Sql::new(format!("SELECT {key},{aggregate}"));
        conditions(&mut sql, user, src, q, false);
        sql.push(format!(" GROUP BY {key} ORDER BY {key} LIMIT 101"));
        let result: Vec<(String, i64, i64)> = sql.build_query_as().fetch_all(tx).await?;
        if result.len() > 100 {
            return Err(Error::Invalid("Narrow the result to 100 groups or fewer"));
        }
        let mut s = Summary {
            count: 0,
            total: 0,
            buckets: vec![],
        };
        for (label, n, total) in result {
            if q.expanded.as_ref().is_none_or(|v| v == &label) {
                s.count += n as usize;
                s.total = s
                    .total
                    .checked_add(total)
                    .ok_or(Error::Invalid("Total exceeds supported range"))?;
            }
            s.buckets.push(Bucket {
                label,
                count: n as usize,
                total,
            });
        }
        Ok(s)
    } else {
        let mut sql = Sql::new(format!("SELECT {aggregate}"));
        conditions(&mut sql, user, src, q, false);
        let (count, total): (i64, i64) = sql.build_query_as().fetch_one(tx).await?;
        Ok(Summary {
            count: count as usize,
            total,
            buckets: vec![],
        })
    }
}
fn entire_manifest(src: &Source, q: &Query) -> bool {
    src.shipments && q.group.is_none() && q.filters.is_empty() && q.search.is_empty()
}

// Cache only the unfiltered shipment aggregate. An MVCC snapshot that
// sees a write also sees its bumped revision. Never cache row data here.
async fn totals(
    tx: &mut sqlx::PgConnection,
    user: &Access,
    src: &Source,
    q: &Query,
    revision: i64,
) -> Result<Summary> {
    if !entire_manifest(src, q) {
        return summary(tx, user, src, q).await;
    }
    struct Aggregate {
        tenant: String,
        dataset: String,
        revision: i64,
        value: Summary,
    }
    static LAST: std::sync::Mutex<Option<Aggregate>> = std::sync::Mutex::new(None);
    if let Some(cached) = LAST.lock().unwrap().as_ref()
        && cached.tenant == user.tenant
        && cached.dataset == q.dataset
        && cached.revision == revision
    {
        return Ok(cached.value.clone());
    }
    let value = summary(tx, user, src, q).await?;
    *LAST.lock().unwrap() = Some(Aggregate {
        tenant: user.tenant.clone(),
        dataset: q.dataset.clone(),
        revision,
        value: value.clone(),
    });
    Ok(value)
}

pub async fn page(headers: HeaderMap, Json(q): Json<Query>) -> Result<Json<Page>> {
    let user = access(&headers).await?;
    let src = source(&user, &q.dataset)?;
    src.schema.validate(&q).map_err(Error::Invalid)?;
    let mut tx = user.db.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    let revision = revision(&mut tx, &user, src).await?;
    // With an exact count at this revision, a tail window can start at
    // the far end of the same index. Reverse every key, including ID ties.
    let seek = q.offset >= WINDOW && entire_manifest(src, &q);
    let mut summary = if q.summary || seek {
        Some(totals(&mut tx, &user, src, &q, revision).await?)
    } else {
        None
    };
    let remaining = summary
        .as_ref()
        .map_or(0, |v| v.count.saturating_sub(q.offset));
    let back = remaining.saturating_sub(WINDOW);
    let reverse = seek && back < q.offset;
    let mut order = q.clone();
    if reverse {
        order.offset = back;
        if order.sort.is_empty() {
            order.sort.push(Sort {
                key: "id".into(),
                desc: false,
            });
        }
        for rule in &mut order.sort {
            rule.desc = !rule.desc;
        }
    }
    let mut result: Vec<(String, i32, Vec<String>)> = rows(&user, src, &order, true)
        .build_query_as()
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    if reverse {
        result.truncate(remaining);
        result.reverse();
    }
    if !q.summary {
        summary = None;
    }
    let rows = result
        .into_iter()
        .map(|(id, version, values)| Record {
            id,
            version,
            values,
        })
        .collect();
    Ok(Json(Page {
        offset: q.offset,
        rows,
        revision,
        summary,
    }))
}
