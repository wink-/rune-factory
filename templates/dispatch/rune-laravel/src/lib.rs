#![forbid(unsafe_code)]
mod accounts;
mod analytics;
pub use analytics::chart;
mod export;
mod read;
mod write;
pub use accounts::*;
use axum::{
    Json,
    http::{HeaderMap, StatusCode},
};
pub use export::{download, export_status, start_export};
use laravel::http::{IntoResponse, Response};
pub use read::{page, push_search, push_shipment_search};
use rune_grid_protocol::*;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{PgPool, Postgres, QueryBuilder};
use std::{collections::BTreeMap, sync::OnceLock};
pub use write::{apply, audit, events};
pub type Result<T> = std::result::Result<T, Error>;

/// Projection expressions are supplied by the application at startup. No SQL comes from a client.
pub struct Source {
    pub schema: Schema,
    pub expressions: BTreeMap<String, &'static str>,
    pub limits: BTreeMap<String, (i64, i64)>,
    pub shipments: bool,
}
impl Source {
    fn allowed(&self, user: &Access) -> bool {
        !self.shipments || user.tenant == "main"
    }
    fn validate(&self) {
        assert!(self.schema.field("id").is_some());
        assert!(
            self.schema
                .field(&self.schema.metric)
                .is_some_and(Field::numeric)
        );
        let mut seen = std::collections::HashSet::new();
        for f in &self.schema.fields {
            assert!(
                seen.insert(&f.key)
                    && !f.key.is_empty()
                    && f.key.bytes().all(|v| v.is_ascii_lowercase() || v == b'_')
            );
            if f.editable {
                assert!(
                    !self.expressions.contains_key(&f.key)
                        && matches!(
                            f.key.as_str(),
                            "qty" | "base" | "cents" | "stage" | "units" | "owner" | "label"
                        )
                );
                assert!(!f.numeric() || self.limits.contains_key(&f.key))
            }
        }
    }
}
struct Service {
    pool: PgPool,
    sources: Vec<Source>,
}
static SERVICE: OnceLock<Service> = OnceLock::new();
fn service() -> &'static Service {
    SERVICE
        .get()
        .expect("Install the grid registry before starting Laravel")
}
pub fn install(pool: PgPool, sources: Vec<Source>) {
    for s in &sources {
        s.validate()
    }
    assert!(SERVICE.set(Service { pool, sources }).is_ok())
}
fn source(user: &Access, id: &str) -> Result<&'static Source> {
    service()
        .sources
        .iter()
        .find(|s| s.schema.id == id && s.allowed(user))
        .ok_or(Error::Forbidden)
}
#[derive(Deserialize)]
pub struct Selection {
    dataset: String,
}
#[derive(Debug)]
pub enum Error {
    Login,
    Forbidden,
    ReadOnly,
    Invalid(&'static str),
    Conflict,
    Internal,
}
impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        eprintln!(
            "Database request failed: {:?}",
            e.as_database_error().and_then(|e| e.code())
        );
        Self::Internal
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Error::Login => (StatusCode::UNAUTHORIZED, "Sign in with a valid access key"),
            Error::Forbidden | Error::ReadOnly => (
                StatusCode::FORBIDDEN,
                "This account cannot perform that action",
            ),
            Error::Conflict => (
                StatusCode::CONFLICT,
                "The selection changed. Refresh and review the records.",
            ),
            Error::Invalid(m) => (StatusCode::UNPROCESSABLE_ENTITY, m),
            Error::Internal => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Unable to complete the request",
            ),
        };
        (status, Json(json!({"error":message}))).into_response()
    }
}
