use super::*;
use axum::response::{
    Sse,
    sse::{Event, KeepAlive},
};
use std::{convert::Infallible, time::Duration};

pub async fn audit(
    tx: &mut sqlx::PgConnection,
    user: &Access,
    dataset: &str,
    id: &str,
    version: i32,
    previous: Value,
    changes: Value,
) -> Result<()> {
    sqlx::query("INSERT INTO grid_audit(tenant,actor,dataset,row_id,version,previous,changes) VALUES ($1,$2,$3,$4,$5,$6,$7)")
      .bind(&user.tenant).bind(&user.login).bind(dataset).bind(id).bind(version).bind(previous).bind(changes).execute(tx).await?;
    Ok(())
}
fn validate(src: &Source, c: &Change) -> Result<()> {
    if c.id.is_empty() || c.id.len() > 96 || c.version < 1 || c.values.is_empty() {
        return Err(Error::Invalid("Check record and version"));
    }
    for (key, value) in &c.values {
        let f = src
            .schema
            .field(key)
            .filter(|f| f.editable)
            .ok_or(Error::Invalid("Field is read-only"))?;
        if f.numeric() {
            let (lo, hi) = src.limits[key];
            if !value.parse::<i64>().is_ok_and(|n| (lo..=hi).contains(&n)) {
                return Err(Error::Invalid("Number is outside the allowed range"));
            }
        } else if value.trim().is_empty()
            || value.len() > 128
            || (!f.options.is_empty() && !f.options.contains(value))
        {
            return Err(Error::Invalid("Invalid text or choice"));
        }
    }
    Ok(())
}
fn identity(sql: &mut read::Sql, user: &Access, src: &Source, c: &Change) {
    sql.push(" WHERE id=")
        .push_bind(c.id.clone())
        .push(" AND version=")
        .push_bind(c.version);
    if !src.shipments {
        sql.push(" AND tenant=")
            .push_bind(user.tenant.clone())
            .push(" AND dataset=")
            .push_bind(src.schema.id.clone());
    }
}
pub async fn apply(headers: HeaderMap, Json(mut batch): Json<Batch>) -> Result<Json<Value>> {
    let user = access(&headers).await?;
    if !user.edit {
        return Err(Error::ReadOnly);
    }
    let src = source(&user, &batch.dataset)?;
    batch.changes.sort_by(|a, b| a.id.cmp(&b.id));
    if !(1..=MAX_BATCH).contains(&batch.changes.len())
        || batch.changes.windows(2).any(|w| w[0].id == w[1].id)
    {
        return Err(Error::Invalid("Choose 1 to 100 different rows"));
    }
    for c in &batch.changes {
        validate(src, c)?;
    }
    let mut tx = user.db.begin().await?;
    let mut versions = serde_json::Map::new();
    let table = if src.shipments {
        "dispatch_shipments"
    } else {
        "grid_records"
    };
    for c in &batch.changes {
        let mut select = read::Sql::new(format!("SELECT to_jsonb(r) FROM {table} AS r"));
        identity(&mut select, &user, src, c);
        select.push(" FOR UPDATE");
        let prior: Value = select
            .build_query_scalar()
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Error::Conflict)?;
        let mut previous = serde_json::Map::new();
        let mut update = read::Sql::new(format!("UPDATE {table} SET version=version+1"));
        for (key, value) in &c.values {
            previous.insert(key.clone(), prior[key].clone());
            update.push(",").push(key).push("=");
            if src.schema.field(key).unwrap().numeric() {
                update.push_bind(value.parse::<i64>().unwrap());
            } else {
                update.push_bind(value.clone());
            }
        }
        identity(&mut update, &user, src, c);
        update.push(" RETURNING version");
        let version: i32 = update
            .build_query_scalar()
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Error::Conflict)?;
        audit(
            &mut tx,
            &user,
            &batch.dataset,
            &c.id,
            version,
            json!(previous),
            json!(c.values),
        )
        .await?;
        versions.insert(c.id.clone(), json!(version));
    }
    let revision: i64 = if src.shipments {
        sqlx::query_scalar("UPDATE dispatch_state SET revision=revision+1 RETURNING revision")
            .fetch_one(&mut *tx)
            .await?
    } else {
        sqlx::query_scalar("INSERT INTO grid_revisions(tenant,dataset,revision) VALUES ($1,$2,1) ON CONFLICT (tenant,dataset) DO UPDATE SET revision=grid_revisions.revision+1 RETURNING revision")
         .bind(&user.tenant).bind(&batch.dataset).fetch_one(&mut *tx).await?
    };
    tx.commit().await?;
    Ok(Json(json!({"revision":revision,"versions":versions})))
}

pub async fn events(
    headers: HeaderMap,
    axum::extract::Query(q): axum::extract::Query<Selection>,
) -> Result<axum::response::Response> {
    let user = access(&headers).await?;
    let src = source(&user, &q.dataset)?;
    let stream = async_stream::stream! {
        let mut last=None;
        loop {
            let Ok(mut conn)=user.db.acquire().await else{break};
            let Ok(rev)=read::revision(&mut conn,&user,src).await else{break};
            drop(conn);
            if last!=Some(rev){
                last=Some(rev);
                let data=Revision{dataset:q.dataset.clone(),revision:rev};
                yield Ok::<_,Infallible>(Event::default().data(json!(data).to_string()));
            }
            tokio::time::sleep(Duration::from_millis(750)).await;
            if access(&headers).await.is_err(){break}
        }
    };
    Ok(axum::response::IntoResponse::into_response(
        Sse::new(stream).keep_alive(KeepAlive::default()),
    ))
}
