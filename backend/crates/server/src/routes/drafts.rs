//! T27: the creator shares a draft (caption + preview link) in the Deal Room; the brand approves
//! or asks for changes before anything is posted. Every draft is checked for a visible ad label.
use axum::{
    extract::{Path, State},
    Json,
};
use domain::disclosure::{self, Disclosure};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    audit,
    auth::{AuthCtx, Authed},
    error::{AppError, AppResult},
    routes::deal_room::load_deal,
    state::AppState,
};

fn code(d: &Disclosure) -> &'static str {
    match d {
        Disclosure::Ok => "ok",
        Disclosure::Late => "late",
        Disclosure::Missing => "missing",
    }
}

#[derive(Deserialize)]
pub struct CheckReq {
    pub caption: String,
}

pub async fn check(_a: Authed, Json(r): Json<CheckReq>) -> Json<Value> {
    let d = disclosure::check(&r.caption);
    Json(json!({ "disclosure": code(&d), "message": disclosure::message(&d) }))
}

async fn drafts_json(st: &AppState, deal: Uuid) -> AppResult<Value> {
    #[allow(clippy::type_complexity)]
    let rows: Vec<(Uuid, i32, String, Option<String>, String, String, Option<String>, chrono::DateTime<chrono::Utc>, Option<chrono::DateTime<chrono::Utc>>)> =
        sqlx::query_as("SELECT id, version, caption, preview_url, disclosure, status, reviewer_note, created_at, decided_at FROM content_draft WHERE deal_id = $1 ORDER BY version DESC")
            .bind(deal)
            .fetch_all(&st.db)
            .await?;
    Ok(
        json!({ "items": rows.into_iter().map(|(id, v, c, u, d, s, n, at, dec)| json!({
        "id": id, "version": v, "caption": c, "preview_url": u, "disclosure": d, "status": s, "reviewer_note": n, "created_at": at, "decided_at": dec,
        "disclosure_message": disclosure::message(&match d.as_str() { "ok" => Disclosure::Ok, "late" => Disclosure::Late, _ => Disclosure::Missing }),
    })).collect::<Vec<_>>() }),
    )
}

async fn party(st: &AppState, ctx: &AuthCtx, deal: Uuid) -> AppResult<(bool, i32)> {
    let d = load_deal(&st.db, deal, false)
        .await
        .map_err(|_| AppError::NotFound)?;
    if d.owner != ctx.profile_id && d.provider != ctx.profile_id {
        return Err(AppError::NotFound);
    }
    Ok((d.owner == ctx.profile_id, d.terms_version))
}

pub async fn list(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(deal): Path<Uuid>,
) -> AppResult<Json<Value>> {
    party(&st, &ctx, deal).await?;
    Ok(Json(drafts_json(&st, deal).await?))
}

#[derive(Deserialize)]
pub struct DraftReq {
    pub caption: String,
    pub preview_url: Option<String>,
}

pub async fn submit(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(deal): Path<Uuid>,
    Json(r): Json<DraftReq>,
) -> AppResult<Json<Value>> {
    let (is_owner, terms) = party(&st, &ctx, deal).await?;
    if is_owner {
        return Err(AppError::Forbidden(
            "Only the creator shares drafts.".into(),
        ));
    }
    if terms == 0 {
        return Err(AppError::Conflict(
            "Agree the terms before sharing drafts.".into(),
        ));
    }
    let caption = r.caption.trim();
    if caption.chars().count() < 5 || caption.chars().count() > 2200 {
        return Err(AppError::Unprocessable(
            "Caption must be 5 to 2,200 characters.".into(),
        ));
    }
    let url = r
        .preview_url
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty());
    if url.is_some_and(|u| !u.starts_with("https://") || u.contains(char::is_whitespace)) {
        return Err(AppError::Unprocessable(
            "Preview link must start with https:// (e.g. a Google Drive or Instagram draft link)."
                .into(),
        ));
    }
    let d = disclosure::check(caption);
    let mut tx = st.db.begin().await?;
    let open: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM content_draft WHERE deal_id = $1 AND status = 'in_review'",
    )
    .bind(deal)
    .fetch_one(&mut *tx)
    .await?;
    if open > 0 {
        return Err(AppError::Conflict(
            "A draft is already waiting for the brand's review.".into(),
        ));
    }
    let v: i32 = sqlx::query_scalar(
        "SELECT COALESCE(max(version), 0) + 1 FROM content_draft WHERE deal_id = $1",
    )
    .bind(deal)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO content_draft (id, deal_id, version, caption, preview_url, disclosure) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(Uuid::now_v7())
        .bind(deal)
        .bind(v)
        .bind(caption)
        .bind(url)
        .bind(code(&d))
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "draft.submitted",
        &format!("deal:{deal}"),
        json!({ "version": v, "disclosure": code(&d) }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(drafts_json(&st, deal).await?))
}

#[derive(Deserialize)]
pub struct ReviewReq {
    pub approve: bool,
    #[serde(default)]
    pub note: String,
}

pub async fn review(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Json(r): Json<ReviewReq>,
) -> AppResult<Json<Value>> {
    let row: Option<(Uuid, String, String)> =
        sqlx::query_as("SELECT deal_id, status, disclosure FROM content_draft WHERE id = $1")
            .bind(id)
            .fetch_optional(&st.db)
            .await?;
    let (deal, status, disc) = row.ok_or(AppError::NotFound)?;
    let (is_owner, _) = party(&st, &ctx, deal).await?;
    if !is_owner {
        return Err(AppError::Forbidden("Only the brand reviews drafts.".into()));
    }
    if status != "in_review" {
        return Err(AppError::Conflict(
            "This draft has already been reviewed.".into(),
        ));
    }
    if r.approve && disc != "ok" {
        return Err(AppError::Unprocessable("This draft can't be approved until the ad label is clearly visible at the start. Ask for changes instead.".into()));
    }
    if !r.approve && r.note.trim().chars().count() < 5 {
        return Err(AppError::Unprocessable(
            "Say what should change (at least 5 characters).".into(),
        ));
    }
    let next = if r.approve {
        "approved"
    } else {
        "changes_requested"
    };
    let mut tx = st.db.begin().await?;
    sqlx::query("UPDATE content_draft SET status = $2, reviewer_note = NULLIF($3,''), decided_at = now() WHERE id = $1")
        .bind(id)
        .bind(next)
        .bind(r.note.trim())
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        &format!("draft.{next}"),
        &format!("deal:{deal}"),
        json!({ "draft": id }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(drafts_json(&st, deal).await?))
}
