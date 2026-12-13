use axum::http::HeaderMap;
pub use rune_laravel::{Error, Result};
pub async fn access(headers: &HeaderMap) -> Result<rune_laravel::Access> {
    let user = rune_laravel::access(headers).await?;
    if user.tenant != "main" {
        return Err(Error::Forbidden);
    }
    Ok(user)
}
