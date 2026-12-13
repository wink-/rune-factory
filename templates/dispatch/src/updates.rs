use crate::api::{Result, access};
use axum::{
    Json,
    http::HeaderMap,
    response::{
        IntoResponse, Sse,
        sse::{Event, KeepAlive},
    },
};
use serde::Deserialize;
use serde_json::Value;
use std::{convert::Infallible, time::Duration};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Change {
    id: String,
    version: i32,
    units: i32,
    cents: i32,
}
pub async fn apply(headers: HeaderMap, Json(changes): Json<Vec<Change>>) -> Result<Json<Value>> {
    use rune_grid_protocol::{Batch, Change as Patch};
    let changes = changes
        .into_iter()
        .map(|c| Patch {
            id: c.id,
            version: c.version,
            values: [
                ("cents".into(), c.cents.to_string()),
                ("units".into(), c.units.to_string()),
            ]
            .into_iter()
            .collect(),
        })
        .collect();
    rune_laravel::apply(
        headers,
        Json(Batch {
            dataset: "dispatch".into(),
            changes,
        }),
    )
    .await
}

pub async fn events(headers: HeaderMap) -> Result<axum::response::Response> {
    let db = access(&headers).await?.db;
    // One short, shared database read per interval, irrespective of the number of connected tabs.
    static WATCH: tokio::sync::OnceCell<tokio::sync::watch::Receiver<i64>> =
        tokio::sync::OnceCell::const_new();
    let mut rx = WATCH
        .get_or_init(|| async move {
            let (tx, rx) = tokio::sync::watch::channel(-1);
            tokio::spawn(async move {
                loop {
                    if let Ok(rev) =
                        sqlx::query_scalar::<_, i64>("SELECT revision FROM dispatch_state")
                            .fetch_one(db)
                            .await
                    {
                        tx.send_if_modified(|current| {
                            let changed = *current != rev;
                            *current = rev;
                            changed
                        });
                    }
                    tokio::time::sleep(Duration::from_millis(750)).await;
                }
            });
            rx
        })
        .await
        .clone();
    let stream = async_stream::stream! {
        loop {
            let revision=*rx.borrow_and_update();
            if revision>=0 {yield Ok::<Event,Infallible>(Event::default().data(revision.to_string()));}
            if rx.changed().await.is_err() || access(&headers).await.is_err(){break;}
        }
    };
    Ok(Sse::new(stream)
        .keep_alive(KeepAlive::default())
        .into_response())
}
