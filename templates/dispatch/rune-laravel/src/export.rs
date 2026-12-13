//! Background CSV exports use a single statement snapshot and bounded memory.
use super::*;
use axum::{body::Body, extract::Query as Params, response::Response as Http};
use futures_util::TryStreamExt;
use std::sync::{
    Arc, LazyLock, Mutex,
    atomic::{AtomicU64, Ordering},
};
use tempfile::TempPath;
use tokio::io::AsyncWriteExt;
use tokio_util::io::ReaderStream;
struct Job {
    tenant: String,
    owner: String,
    done: Option<Result<(Arc<TempPath>, usize)>>,
}
static JOBS: LazyLock<Mutex<BTreeMap<u64, Job>>> = LazyLock::new(|| Mutex::new(BTreeMap::new()));
static NEXT: AtomicU64 = AtomicU64::new(1);
#[derive(Deserialize)]
pub struct Ticket {
    job: u64,
}
fn owned<'a>(jobs: &'a BTreeMap<u64, Job>, user: &Access, t: &Ticket) -> Result<&'a Job> {
    jobs.get(&t.job)
        .filter(|j| j.tenant == user.tenant && j.owner == user.login)
        .ok_or(Error::Forbidden)
}
pub async fn start_export(headers: HeaderMap, Json(q): Json<Query>) -> Result<Json<Value>> {
    let user = access(&headers).await?;
    let src = source(&user, &q.dataset)?;
    src.schema.validate(&q).map_err(Error::Invalid)?;
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    {
        let mut jobs = JOBS.lock().unwrap();
        if jobs.len() >= 24 || jobs.values().filter(|j| j.done.is_none()).count() >= 3 {
            return Err(Error::Invalid("Export queue full. Try again later"));
        }
        jobs.insert(
            id,
            Job {
                tenant: user.tenant.clone(),
                owner: user.login.clone(),
                done: None,
            },
        );
    }
    tokio::spawn(async move {
        let data = write_csv(user, src, q).await;
        if let Some(job) = JOBS.lock().unwrap().get_mut(&id) {
            job.done = Some(data)
        }
        tokio::time::sleep(std::time::Duration::from_secs(600)).await;
        JOBS.lock().unwrap().remove(&id);
    });
    Ok(Json(json!({"job":id})))
}
async fn write_csv(user: Access, src: &Source, q: Query) -> Result<(Arc<TempPath>, usize)> {
    let (handle, path) = tempfile::NamedTempFile::new()
        .map_err(|_| Error::Internal)?
        .into_parts();
    let mut file = tokio::fs::File::from_std(handle);
    let mut sql = read::rows(&user, src, &q, false);
    let mut rows = sql
        .build_query_as::<(String, i32, Vec<String>)>()
        .fetch(user.db);
    let mut count = 0;
    let mut buffer = csv::Writer::from_writer(Vec::new());
    buffer
        .write_record(src.schema.fields.iter().map(|f| &f.title))
        .map_err(|_| Error::Internal)?;
    while let Some((_, _, mut row)) = rows.try_next().await? {
        for (value, field) in row.iter_mut().zip(&src.schema.fields) {
            if matches!(
                field.kind,
                Kind::Money | Kind::Signed | Kind::Percent | Kind::Ratio
            ) {
                *value = fixed(value.parse().map_err(|_| Error::Internal)?);
            } else if !field.numeric()
                && (value.trim_start().starts_with(['=', '+', '-', '@'])
                    || value.starts_with(['\n', '\r', '\t']))
            {
                value.insert(0, '\'');
            }
        }
        buffer.write_record(row).map_err(|_| Error::Internal)?;
        count += 1;
        if count % 1024 == 0 {
            file.write_all(&buffer.into_inner().map_err(|_| Error::Internal)?)
                .await
                .map_err(|_| Error::Internal)?;
            buffer = csv::Writer::from_writer(Vec::new());
        }
    }
    file.write_all(&buffer.into_inner().map_err(|_| Error::Internal)?)
        .await
        .map_err(|_| Error::Internal)?;
    file.flush().await.map_err(|_| Error::Internal)?;
    Ok((Arc::new(path), count))
}
pub async fn export_status(headers: HeaderMap, Params(t): Params<Ticket>) -> Result<Json<Value>> {
    let user = access(&headers).await?;
    let jobs = JOBS.lock().unwrap();
    let data = match &owned(&jobs, &user, &t)?.done {
        None => json!({"state":"working"}),
        Some(Ok((_, n))) => json!({"state":"ready","rows":n}),
        Some(Err(_)) => json!({"state":"failed"}),
    };
    Ok(Json(data))
}
pub async fn download(headers: HeaderMap, Params(t): Params<Ticket>) -> Result<Http> {
    let user = access(&headers).await?;
    let path = {
        let jobs = JOBS.lock().unwrap();
        let Some(Ok((path, _))) = &owned(&jobs, &user, &t)?.done else {
            return Err(Error::Conflict);
        };
        Arc::clone(path)
    };
    let file = tokio::fs::File::open(path.as_ref())
        .await
        .map_err(|_| Error::Internal)?;
    Http::builder()
        .header("content-type", "text/csv; charset=utf-8")
        .header("content-disposition", "attachment; filename=records.csv")
        .body(Body::from_stream(ReaderStream::new(file)))
        .map_err(|_| Error::Internal)
}
