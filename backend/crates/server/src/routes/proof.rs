//! T34: proof of use. A campaign can ask each participant for a receipt or a photo of the product in use.
//! The image is private (participant, lead and brand only) and a receipt reused by someone else is flagged.
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::AuthCtx,
    error::{AppError, AppResult},
    state::AppState,
};

pub const KINDS: &[&str] = &["receipt", "photo"];

pub async fn required(st: &AppState, campaign: Uuid) -> AppResult<Option<String>> {
    Ok(
        sqlx::query_scalar::<_, Option<String>>(
            "SELECT proof_required FROM campaign WHERE id = $1",
        )
        .bind(campaign)
        .fetch_optional(&st.db)
        .await?
        .flatten(),
    )
}

pub async fn set_required(st: &AppState, campaign: Uuid, kind: &str) -> AppResult<()> {
    sqlx::query("UPDATE campaign SET proof_required = $2 WHERE id = $1")
        .bind(campaign)
        .bind(kind)
        .execute(&st.db)
        .await?;
    Ok(())
}

/// POST /participations/{id}/proof — raw image bytes, after consent and before submitting.
pub async fn upload(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(pid): Path<Uuid>,
    body: Bytes,
) -> AppResult<Json<Value>> {
    let row: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT campaign_id, status FROM participation WHERE id = $1 AND participant_profile = $2",
    )
    .bind(pid)
    .bind(ctx.profile_id)
    .fetch_optional(&st.db)
    .await?;
    let (cid, status) = row.ok_or(AppError::NotFound)?;
    if required(&st, cid).await?.is_none() {
        return Err(AppError::Conflict(
            "This campaign does not ask for proof.".into(),
        ));
    }
    if status != "consented" {
        return Err(AppError::Conflict(
            "Proof can be added after you agree to the task and before you submit.".into(),
        ));
    }
    let (media, mut tx) = crate::routes::media::store(&st, ctx.account_id, "proof", &body).await?;
    let reused: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM participation p JOIN media m ON m.id = p.proof_media
           WHERE p.campaign_id = $1 AND p.id <> $2 AND m.sha256 = (SELECT sha256 FROM media WHERE id = $3))",
    )
    .bind(cid)
    .bind(pid)
    .bind(media)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("UPDATE participation SET proof_media = $2, proof_reused = $3 WHERE id = $1")
        .bind(pid)
        .bind(media)
        .bind(reused)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(json!({ "has_proof": true, "reused": reused })))
}

/// GET /participations/{id}/proof — the participant, the campaign's lead or the brand.
pub async fn view(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(pid): Path<Uuid>,
) -> AppResult<Response> {
    let row: Option<(String, Vec<u8>)> = sqlx::query_as(
        "SELECT m.mime, m.bytes FROM participation p JOIN campaign c ON c.id = p.campaign_id JOIN media m ON m.id = p.proof_media
         WHERE p.id = $1 AND (p.participant_profile = $2 OR c.owner_profile = $2 OR c.lead_profile = $2)",
    )
    .bind(pid)
    .bind(ctx.profile_id)
    .fetch_optional(&st.db)
    .await?;
    let (mime, bytes) = row.ok_or(AppError::NotFound)?;
    let mut h = HeaderMap::new();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_str(&mime)
            .unwrap_or(HeaderValue::from_static("application/octet-stream")),
    );
    h.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("private, no-store"),
    );
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("default-src 'none'"),
    );
    Ok((StatusCode::OK, h, bytes).into_response())
}
