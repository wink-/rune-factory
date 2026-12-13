#![forbid(unsafe_code)]
mod api;
mod catalog;
mod export;
mod manifest;
mod updates;

use axum::{
    Router,
    http::{HeaderValue, header::CACHE_CONTROL},
};
use laravel::Application;
use sqlx::postgres::PgPoolOptions;
use std::env;
use tower_http::{services::ServeDir, set_header::SetResponseHeaderLayer};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let database = env::var("DATABASE_URL").or_else(|_| env::var("DB_URL"))?;
    let pool = PgPoolOptions::new()
        .max_connections(12)
        .acquire_timeout(std::time::Duration::from_secs(5))
        .connect(&database)
        .await?;
    match env::args().nth(1).as_deref() {
        Some("provision") => {
            rune_laravel::migrate(&pool).await?;
            sqlx::raw_sql(include_str!("../sql/schema.sql"))
                .execute(&pool)
                .await?;
            return Ok(());
        }
        Some(cmd @ ("account" | "revoke")) => {
            rune_laravel::account(&pool, cmd == "revoke").await?;
            return Ok(());
        }
        Some("sample") if env::var("APP_ENV").as_deref() == Ok("local") => {
            rune_laravel::local_accounts(&pool).await?;
            sqlx::raw_sql(include_str!("../sql/apps.sql"))
                .execute(&pool)
                .await?;
            sqlx::raw_sql(include_str!("../sql/analytics.sql"))
                .execute(&pool)
                .await?;
            sqlx::raw_sql(include_str!("../sql/sample.sql"))
                .execute(&pool)
                .await?;
            return Ok(());
        }
        Some("serve") | None => (),
        _ => return Err("Expected serve, provision, account, revoke or local sample".into()),
    }
    sqlx::query("SELECT revision FROM dispatch_state")
        .execute(&pool)
        .await?;
    rune_laravel::install(pool, catalog::sources());
    let app = Application::configure()
        .with_routing(|routing, _| {
            routing
                .api(|r| {
                    r.get("/grid/session", rune_laravel::session);
                    r.post("/grid/chart", rune_laravel::chart);
                    r.post("/grid/query", rune_laravel::page);
                    r.post("/grid/changes", rune_laravel::apply);
                    r.post("/grid/preferences", rune_laravel::preferences);
                    r.get("/grid/history", rune_laravel::history);
                    r.get("/grid/events", rune_laravel::events);
                    r.post("/grid/export", rune_laravel::start_export);
                    r.get("/grid/status", rune_laravel::export_status);
                    r.get("/grid/download", rune_laravel::download);
                    r.get("/shipments", manifest::page);
                    r.get("/groups", manifest::groups);
                    r.post("/edits", updates::apply);
                    r.get("/events", updates::events);
                    r.post("/export", export::download);
                })
                .health("/up");
        })
        .create();
    app.boot()
        .await
        .map_err(|e| format!("Laravel boot failed: {e:?}"))?;
    let cfg = &app.config().server;
    let listener = tokio::net::TcpListener::bind((cfg.host.as_str(), cfg.port)).await?;
    println!("Dispatch listening on {}", listener.local_addr()?);
    let api = app.into_router().layer(SetResponseHeaderLayer::overriding(
        CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    ));
    // Only the prepared static directory is public. Every API route uses the Laravel kernel.
    let routes = Router::new()
        .route_service("/api/{*path}", api.clone().into_service())
        .route_service("/up", api.into_service())
        .fallback_service(
            ServeDir::new("public")
                .precompressed_br()
                .precompressed_gzip(),
        );
    axum::serve(listener, routes).await?;
    Ok(())
}
