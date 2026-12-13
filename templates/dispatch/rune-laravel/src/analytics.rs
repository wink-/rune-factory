//! Chart projections share the row allowlist, tenant boundary and query predicates.
//! Never accept user SQL or aggregate the limited display window.
use super::*;
use sqlx::PgConnection;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    query: Query,
    plots: Vec<Plot>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Plot {
    axis: String,
    measure: String,
    #[serde(default)]
    second: String,
    operation: String,
    #[serde(default)]
    ticker: String,
}

fn expression(schema: &Schema, key: &str, op: &str) -> Result<String> {
    if key == "@count" {
        return Ok("count(*)".into());
    }
    if key == "@open" && schema.id == "ledger" {
        return Ok("sum(CASE WHEN stage='Open' THEN cents ELSE 0 END)".into());
    }
    if key == "@conversion" && schema.id == "crm" {
        return Ok("round(10000*avg((stage='Won')::int))".into());
    }
    let f = schema
        .field(key)
        .filter(|v| v.numeric())
        .ok_or(Error::Invalid("Choose a numeric measure"))?;
    let function = match op {
        "sum" => "sum",
        "avg" => "avg",
        "max" => "max",
        "min" => "min",
        _ => return Err(Error::Invalid("Unknown chart calculation")),
    };
    Ok(format!("{function}({})", f.key))
}

async fn project(
    conn: &mut PgConnection,
    user: &Access,
    src: &Source,
    q: &Query,
    p: &Plot,
) -> Result<Value> {
    if p.operation == "ohlc" {
        if !src.shipments && q.dataset == "portfolio" && p.ticker.len() <= 96 {
            return candles(conn, user, src, q, &p.ticker).await;
        }
        return Err(Error::Invalid("Price history requires a portfolio"));
    }
    let axis = src
        .schema
        .field(&p.axis)
        .ok_or(Error::Invalid("Unknown chart dimension"))?;
    if p.operation == "bins" {
        if !axis.numeric() {
            return Err(Error::Invalid("Choose a numeric histogram field"));
        }
        let mut sql = read::Sql::new(format!(
            "WITH matches AS (SELECT {}::numeric AS x",
            axis.key
        ));
        read::conditions(&mut sql, user, src, q, true);
        sql.push("), bounds AS (SELECT min(x) AS lo,max(x) AS hi,greatest(1,ceil((max(x)-min(x)+1)/16)) AS width FROM matches),
          buckets AS (SELECT lo+floor((x-lo)/width)*width AS edge,count(*) AS n FROM matches CROSS JOIN bounds GROUP BY 1)
          SELECT edge::bigint::text,(edge+width-1)::bigint::text,coalesce(n,0) FROM bounds
          CROSS JOIN LATERAL generate_series(lo,hi,width) AS points(edge) LEFT JOIN buckets USING(edge) ORDER BY points.edge");
        let rows: Vec<(String, String, i64)> = sql.build_query_as().fetch_all(conn).await?;
        return Ok(json!(
            rows.into_iter()
                .map(|(key, end, n)| json!({"key":key,"end":end,"count":n,"value":n}))
                .collect::<Vec<_>>()
        ));
    }
    if !matches!(p.operation.as_str(), "sum" | "avg" | "max" | "min") {
        return Err(Error::Invalid("Unknown chart operation"));
    }
    let measure = expression(&src.schema, &p.measure, &p.operation)?;
    let second = if p.second.is_empty() {
        "0".into()
    } else {
        expression(&src.schema, &p.second, &p.operation)?
    };
    let mut sql = read::Sql::new(format!(
        "SELECT {}::text,({measure})::float8,({second})::float8,count(*)",
        axis.key
    ));
    read::conditions(&mut sql, user, src, q, true);
    sql.push(format!(
        " GROUP BY {} ORDER BY records.{} LIMIT 513",
        axis.key, axis.key
    ));
    let result: Vec<(String, f64, f64, i64)> = sql.build_query_as().fetch_all(conn).await?;
    if result.len() > 512 {
        return Ok(json!({"error":"More than 512 groups. Filter or choose another column."}));
    }
    Ok(json!(result.into_iter().map(|(key,value,other,count)|json!({"key":key,"value":value,"other":other,"count":count})).collect::<Vec<_>>()))
}
async fn candles(
    conn: &mut PgConnection,
    user: &Access,
    src: &Source,
    q: &Query,
    ticker: &str,
) -> Result<Value> {
    let mut sql = read::Sql::new("WITH filtered AS (SELECT id,cents");
    read::conditions(&mut sql, user, src, q, true);
    sql.push("), holding AS (SELECT id,cents FROM filtered ORDER BY (id=")
       .push_bind(ticker.to_owned()).push(") DESC,id LIMIT 1),
       prices AS (SELECT id, day,opening,high,low,volume,
       CASE WHEN row_number() OVER(ORDER BY day DESC)=1 THEN cents ELSE closing END AS closing
       FROM holding JOIN grid_bars ON ticker=id WHERE tenant=").push_bind(user.tenant.clone())
       .push(" ORDER BY day DESC LIMIT 512)
       SELECT json_build_object('key',day::text,'label',day::text,'open',opening,'value',closing,
         'high',greatest(high,closing),'low',least(low,closing),'other',volume,'ticker',id,'count',1)
         FROM prices ORDER BY day");
    let points: Vec<Value> = sql.build_query_scalar().fetch_all(conn).await?;
    Ok(json!(points))
}

pub async fn chart(headers: HeaderMap, Json(req): Json<Request>) -> Result<Json<Value>> {
    let user = access(&headers).await?;
    let q = &req.query;
    let src = source(&user, &q.dataset)?;
    src.schema.validate(q).map_err(Error::Invalid)?;
    if !(1..=2).contains(&req.plots.len()) {
        return Err(Error::Invalid("Choose one or two panels"));
    }
    let mut tx = user.db.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
        .execute(&mut *tx)
        .await?;
    let revision = read::revision(&mut tx, &user, src).await?;
    let mut plots = Vec::new();
    for p in &req.plots {
        plots.push(project(&mut tx, &user, src, q, p).await?)
    }
    let mut sparks = BTreeMap::new();
    if q.dataset == "portfolio" && !src.shipments {
        let mut sql = read::Sql::new("WITH held AS (SELECT id,cents");
        read::conditions(&mut sql, &user, src, q, true);
        sql.push(" ORDER BY id LIMIT 192)
            SELECT id, array_agg(CASE WHEN pos=1 THEN cents ELSE closing END ORDER BY day)
            FROM held CROSS JOIN LATERAL (
            SELECT day,closing,row_number() OVER(ORDER BY day DESC) AS pos FROM grid_bars WHERE tenant=")
            .push_bind(user.tenant.clone()).push(" AND ticker=id ORDER BY day DESC LIMIT 24) bars GROUP BY id");
        let histories: Vec<(String, Vec<i64>)> = sql.build_query_as().fetch_all(&mut *tx).await?;
        sparks.extend(histories);
    }
    tx.commit().await?;
    Ok(Json(
        json!({"revision":revision,"plots":plots,"sparks":sparks}),
    ))
}
