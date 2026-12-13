use super::*;
use sha2::{Digest, Sha256};
use std::env;

pub async fn migrate(pool: &PgPool) -> Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(56123984)")
        .execute(&mut *tx)
        .await?;
    sqlx::query("CREATE TABLE IF NOT EXISTS grid_migrations(version int PRIMARY KEY, applied timestamptz NOT NULL DEFAULT now(), checksum bytea NOT NULL)").execute(&mut *tx).await?;
    for (version, script) in [
        (1i32, include_str!("schema.sql")),
        (2, include_str!("analytics.sql")),
    ] {
        let checksum = Sha256::digest(script).to_vec();
        let previous: Option<Vec<u8>> =
            sqlx::query_scalar("SELECT checksum FROM grid_migrations WHERE version=$1")
                .bind(version)
                .fetch_optional(&mut *tx)
                .await?;
        if let Some(previous) = previous {
            if checksum != previous {
                return Err(Error::Invalid("Applied migration changed"));
            }
            continue;
        }
        sqlx::raw_sql(script).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO grid_migrations(version,checksum) VALUES ($1,$2)")
            .bind(version)
            .bind(checksum)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn grant(pool: &PgPool, tenant: &str, login: &str, role: &str, key: &str) -> Result<()> {
    if [login, tenant].iter().any(|v| {
        v.is_empty()
            || v.len() > 64
            || !v
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_@.".contains(&b))
    }) || !matches!(role, "admin" | "editor" | "reader")
        || key.len() < 32
        || !key.bytes().all(|c| c.is_ascii_graphic())
    {
        return Err(Error::Invalid("Check tenant, login, role and access key"));
    }
    sqlx::query("INSERT INTO grid_users(tenant,login,role,digest) VALUES ($1,$2,$3,$4) ON CONFLICT (tenant,login) DO UPDATE SET digest=excluded.digest,role=excluded.role,enabled=true")
        .bind(tenant).bind(login).bind(role).bind(Sha256::digest(key).to_vec()).execute(pool).await?;
    Ok(())
}
pub async fn account(pool: &PgPool, revoke: bool) -> Result<()> {
    let get = |key| env::var(key).map_err(|_| Error::Invalid("Missing account settings"));
    let tenant = get("GRID_TENANT")?;
    let user = get("GRID_USER")?;
    if revoke {
        if sqlx::query("UPDATE grid_users SET enabled=false WHERE tenant=$1 AND login=$2")
            .bind(tenant)
            .bind(user)
            .execute(pool)
            .await?
            .rows_affected()
            != 1
        {
            return Err(Error::Invalid("Unknown account"));
        }
        return Ok(());
    }
    grant(
        pool,
        &tenant,
        &user,
        &get("GRID_ROLE")?,
        &get("GRID_ACCESS_KEY")?,
    )
    .await
}
pub async fn local_accounts(pool: &PgPool) -> Result<()> {
    if env::var("APP_ENV").as_deref() != Ok("local") {
        return Err(Error::Forbidden);
    }
    for (tenant, name, role, key) in [
        ("main", "alex", "editor", "DISPATCH_EDITOR_KEY"),
        ("main", "sam", "reader", "DISPATCH_READER_KEY"),
        ("studio", "jo", "editor", "GRID_SECOND_KEY"),
        ("main", "morgan", "admin", "GRID_ADMIN_KEY"),
    ] {
        grant(
            pool,
            tenant,
            name,
            role,
            &env::var(key).map_err(|_| Error::Invalid("Missing local key"))?,
        )
        .await?;
    }
    Ok(())
}

#[derive(Clone)]
pub struct Access {
    pub db: &'static PgPool,
    pub tenant: String,
    pub login: String,
    pub role: String,
    pub edit: bool,
}
pub async fn access(headers: &HeaderMap) -> Result<Access> {
    let key = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .ok_or(Error::Login)?;
    let db = &service().pool;
    let (tenant, login, role): (String, String, String) =
        sqlx::query_as("SELECT tenant,login,role FROM grid_users WHERE enabled AND digest=$1")
            .bind(Sha256::digest(key).to_vec())
            .fetch_optional(db)
            .await?
            .ok_or(Error::Login)?;
    Ok(Access {
        db,
        tenant,
        login,
        edit: role != "reader",
        role,
    })
}
pub async fn session(headers: HeaderMap) -> Result<Json<Value>> {
    let user = access(&headers).await?;
    let apps: Vec<_> = service()
        .sources
        .iter()
        .filter(|s| s.allowed(&user))
        .map(|s| &s.schema)
        .collect();
    let prefs: Vec<(String, Value)> = sqlx::query_as(
        "SELECT dataset,settings FROM grid_preferences WHERE tenant=$1 AND login=$2",
    )
    .bind(&user.tenant)
    .bind(&user.login)
    .fetch_all(user.db)
    .await?;
    Ok(Json(
        json!({"user":user.login,"tenant":user.tenant,"role":user.role,"apps":apps,"preferences":prefs.into_iter().collect::<serde_json::Map<_,_>>()}),
    ))
}
#[derive(Deserialize)]
pub struct Preference {
    dataset: String,
    settings: Value,
}
pub async fn preferences(headers: HeaderMap, Json(data): Json<Preference>) -> Result<Json<Value>> {
    let user = access(&headers).await?;
    source(&user, &data.dataset)?;
    if !data.settings.is_object() || data.settings.to_string().len() > 65536 {
        return Err(Error::Invalid("Check saved settings"));
    }
    sqlx::query("INSERT INTO grid_preferences(tenant,login,dataset,settings) VALUES($1,$2,$3,$4) ON CONFLICT (tenant,login,dataset) DO UPDATE SET settings=excluded.settings")
      .bind(user.tenant).bind(user.login).bind(data.dataset).bind(data.settings).execute(user.db).await?;
    Ok(Json(json!({"saved":true})))
}
pub async fn history(
    headers: HeaderMap,
    axum::extract::Query(q): axum::extract::Query<Selection>,
) -> Result<Json<Value>> {
    let user = access(&headers).await?;
    source(&user, &q.dataset)?;
    if user.role == "reader" {
        return Err(Error::Forbidden);
    }
    let rows:Vec<Value>=sqlx::query_scalar("SELECT row_to_json(a) FROM (SELECT seq,occurred,actor,row_id,version,previous,changes FROM grid_audit WHERE tenant=$1 AND dataset=$2 AND ($3 OR actor=$4) ORDER BY seq DESC LIMIT 100) a")
        .bind(&user.tenant).bind(q.dataset).bind(user.role=="admin").bind(user.login).fetch_all(user.db).await?;
    Ok(Json(json!(rows)))
}
