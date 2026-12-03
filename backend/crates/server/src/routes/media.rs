//! T21: profile photos and brand logos. Images arrive already resized by the browser;
//! the server checks the real file type from its first bytes, caps the size and serves
//! them immutably (a new upload gets a new id, so caches never go stale).
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    audit,
    auth::{AuthCtx, Authed},
    error::{AppError, AppResult},
    state::AppState,
};

pub const MAX_BYTES: usize = 400 * 1024;

/// Detects the image type from magic bytes; the client's Content-Type is not trusted.
pub fn sniff(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if b.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if b.len() > 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Some("image/webp")
    } else {
        None
    }
}

pub fn url(id: Option<Uuid>) -> Option<String> {
    id.map(|i| format!("/media/{i}"))
}

pub(crate) async fn store(
    st: &AppState,
    account: Uuid,
    kind: &str,
    body: &Bytes,
) -> AppResult<(Uuid, sqlx::Transaction<'static, sqlx::Postgres>)> {
    if body.is_empty() {
        return Err(AppError::Unprocessable("Choose an image to upload.".into()));
    }
    if body.len() > MAX_BYTES {
        return Err(AppError::Unprocessable(
            "Image is too large (max 400 KB after resizing).".into(),
        ));
    }
    let Some(mime) = sniff(body) else {
        return Err(AppError::Unprocessable(
            "Use a JPEG, PNG or WebP image.".into(),
        ));
    };
    let id = Uuid::now_v7();
    let hash = hex::encode(Sha256::digest(body));
    let mut tx = st.db.begin().await?;
    sqlx::query("INSERT INTO media (id, owner_account, kind, mime, bytes, sha256) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(id)
        .bind(account)
        .bind(kind)
        .bind(mime)
        .bind(body.as_ref())
        .bind(&hash)
        .execute(&mut *tx)
        .await?;
    Ok((id, tx))
}

/// Upload or replace the signed-in person's profile photo (raw image bytes as the body).
pub async fn upload_avatar(
    State(st): State<AppState>,
    a: Authed,
    body: Bytes,
) -> AppResult<Json<Value>> {
    let (id, mut tx) = store(&st, a.account_id, "avatar", &body).await?;
    sqlx::query("UPDATE account SET avatar_media = $1, updated_at = now() WHERE id = $2")
        .bind(id)
        .bind(a.account_id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut tx,
        Some(a.account_id),
        "media.avatar_set",
        &format!("account:{}", a.account_id),
        json!({ "media": id }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "url": url(Some(id)) })))
}

/// Upload or replace the brand's official logo. The organisation must be registered first.
pub async fn upload_logo(
    State(st): State<AppState>,
    ctx: AuthCtx,
    body: Bytes,
) -> AppResult<Json<Value>> {
    ctx.require(&["business"])?;
    let org: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM organisation WHERE owner_profile = $1")
            .bind(ctx.profile_id)
            .fetch_optional(&st.db)
            .await?;
    let Some(org) = org else {
        return Err(AppError::Conflict(
            "Register your organisation before adding a logo.".into(),
        ));
    };
    let (id, mut tx) = store(&st, ctx.account_id, "logo", &body).await?;
    sqlx::query("UPDATE organisation SET logo_media = $1 WHERE id = $2")
        .bind(id)
        .bind(org)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "media.logo_set",
        &format!("organisation:{org}"),
        json!({ "media": id }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "url": url(Some(id)) })))
}

/// Public, cache-forever image delivery.
pub async fn get_media(State(st): State<AppState>, Path(id): Path<Uuid>) -> Response {
    let row: Result<Option<(String, Vec<u8>)>, _> =
        sqlx::query_as("SELECT mime, bytes FROM media WHERE id = $1 AND kind <> 'proof'")
            .bind(id)
            .fetch_optional(&st.db)
            .await;
    match row {
        Ok(Some((mime, bytes))) => {
            let mut h = HeaderMap::new();
            h.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_str(&mime)
                    .unwrap_or(HeaderValue::from_static("application/octet-stream")),
            );
            h.insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
            h.insert(
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            );
            h.insert(
                header::CONTENT_SECURITY_POLICY,
                HeaderValue::from_static("default-src 'none'"),
            );
            h.insert(
                "cross-origin-resource-policy",
                HeaderValue::from_static("cross-origin"),
            );
            (StatusCode::OK, h, bytes).into_response()
        }
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sniffs_real_types_only() {
        assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0]), Some("image/jpeg"));
        assert_eq!(sniff(b"\x89PNG\r\n\x1a\n...."), Some("image/png"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8 "), Some("image/webp"));
        assert_eq!(sniff(b"<svg onload=alert(1)>"), None);
        assert_eq!(sniff(b"GIF89a"), None);
    }
}
