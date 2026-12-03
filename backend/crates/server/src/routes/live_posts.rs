//! T35: post-live checks. After posting, the creator adds the live link; the brand confirms it is still up,
//! and a post that stays up for the agreed number of days is marked "kept up". A post taken down early is recorded.
use axum::{
    extract::{Path, State},
    Json,
};
use domain::{claims, disclosure};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    audit,
    auth::AuthCtx,
    error::{AppError, AppResult},
    routes::deal_room::load_deal,
    state::AppState,
};

async fn party(st: &AppState, ctx: &AuthCtx, deal: Uuid) -> AppResult<bool> {
    let d = load_deal(&st.db, deal, false)
        .await
        .map_err(|_| AppError::NotFound)?;
    if d.owner != ctx.profile_id && d.provider != ctx.profile_id {
        return Err(AppError::NotFound);
    }
    Ok(d.owner == ctx.profile_id)
}

fn today() -> chrono::NaiveDate {
    chrono::Utc::now().date_naive()
}

pub async fn posts_json(st: &AppState, deal: Uuid) -> AppResult<Value> {
    #[allow(clippy::type_complexity)]
    let rows: Vec<(Uuid, String, String, chrono::NaiveDate, i32, String, Value, i64, Option<chrono::DateTime<chrono::Utc>>, Option<bool>)> = sqlx::query_as(
        "SELECT p.id, p.url, p.caption, p.posted_on, p.keep_days, p.status, p.claims,
                (SELECT count(*) FROM live_post_check c WHERE c.post_id = p.id),
                (SELECT max(checked_at) FROM live_post_check c WHERE c.post_id = p.id),
                (SELECT still_up FROM live_post_check c WHERE c.post_id = p.id ORDER BY checked_at DESC LIMIT 1)
         FROM live_post p WHERE p.deal_id = $1 ORDER BY p.created_at DESC",
    )
    .bind(deal)
    .fetch_all(&st.db)
    .await?;
    let t = today();
    Ok(
        json!({ "items": rows.into_iter().map(|(id, url, cap, on, days, status, cl, checks, last, last_up)| {
        let until = claims::keep_up_until(on, days);
        json!({ "id": id, "url": url, "caption": cap, "posted_on": on, "keep_days": days, "keep_until": until, "status": status,
                "days_left": (until - t).num_days().max(0), "period_over": t >= until, "claims": cl,
                "checks": checks, "last_checked_at": last, "last_still_up": last_up })
    }).collect::<Vec<_>>() }),
    )
}

pub async fn list(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(deal): Path<Uuid>,
) -> AppResult<Json<Value>> {
    party(&st, &ctx, deal).await?;
    Ok(Json(posts_json(&st, deal).await?))
}

#[derive(Deserialize)]
pub struct PostReq {
    pub url: String,
    pub caption: String,
    pub posted_on: Option<chrono::NaiveDate>,
    pub keep_days: Option<i32>,
}

/// POST /deals/{id}/live-posts — creator adds the link once the approved content is live.
pub async fn add(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(deal): Path<Uuid>,
    Json(r): Json<PostReq>,
) -> AppResult<Json<Value>> {
    if party(&st, &ctx, deal).await? {
        return Err(AppError::Forbidden(
            "Only the creator adds live posts.".into(),
        ));
    }
    let approved: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM content_draft WHERE deal_id = $1 AND status = 'approved')",
    )
    .bind(deal)
    .fetch_one(&st.db)
    .await?;
    if !approved {
        return Err(AppError::Conflict(
            "Get a draft approved by the brand before posting.".into(),
        ));
    }
    let url = r.url.trim();
    if !url.starts_with("https://") || url.contains(char::is_whitespace) || url.len() > 500 {
        return Err(AppError::Unprocessable(
            "Add the full link to the live post (starting with https://).".into(),
        ));
    }
    let caption = r.caption.trim();
    if caption.chars().count() < 5 || caption.chars().count() > 2200 {
        return Err(AppError::Unprocessable(
            "Paste the caption as posted (5 to 2,200 characters).".into(),
        ));
    }
    if disclosure::check(caption) != disclosure::Disclosure::Ok {
        return Err(AppError::Unprocessable(
            "The posted caption must show the ad label at the start, as in the approved draft."
                .into(),
        ));
    }
    let on = r.posted_on.unwrap_or_else(today);
    if on > today() || on < today() - chrono::Duration::days(30) {
        return Err(AppError::Unprocessable(
            "Posting date must be within the last 30 days.".into(),
        ));
    }
    let days = r.keep_days.unwrap_or(30);
    if !(1..=365).contains(&days) {
        return Err(AppError::Unprocessable(
            "Keep-up period must be 1 to 365 days.".into(),
        ));
    }
    let flags = serde_json::to_value(claims::check(caption)).unwrap_or(json!([]));
    let mut tx = st.db.begin().await?;
    sqlx::query("INSERT INTO live_post (id, deal_id, url, caption, posted_on, keep_days, claims) VALUES ($1,$2,$3,$4,$5,$6,$7)")
        .bind(Uuid::now_v7())
        .bind(deal)
        .bind(url)
        .bind(caption)
        .bind(on)
        .bind(days)
        .bind(&flags)
        .execute(&mut *tx)
        .await
        .map_err(|e| match AppError::from(e) {
            AppError::Conflict(_) => AppError::Conflict("This link has already been added.".into()),
            o => o,
        })?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "live_post.added",
        &format!("deal:{deal}"),
        json!({ "url": url, "keep_days": days }),
    )
    .await?;
    tx.commit().await?;
    crate::routes::notifications::deal(
        &st,
        deal,
        true,
        "live_post",
        "{other} posted the approved content",
        &format!("Open the link and confirm it stays up for {days} days."),
    )
    .await;
    Ok(Json(posts_json(&st, deal).await?))
}

#[derive(Deserialize)]
pub struct CheckReq {
    pub still_up: bool,
    #[serde(default)]
    pub note: String,
}

/// POST /live-posts/{id}/check — brand records that it opened the link and whether the post is still up.
pub async fn check(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Json(r): Json<CheckReq>,
) -> AppResult<Json<Value>> {
    let row: Option<(Uuid, String, chrono::NaiveDate, i32)> =
        sqlx::query_as("SELECT deal_id, status, posted_on, keep_days FROM live_post WHERE id = $1")
            .bind(id)
            .fetch_optional(&st.db)
            .await?;
    let (deal, status, on, days) = row.ok_or(AppError::NotFound)?;
    if !party(&st, &ctx, deal).await? {
        return Err(AppError::Forbidden("Only the brand records checks.".into()));
    }
    if status != "live" {
        return Err(AppError::Conflict(
            "This post's check period is already closed.".into(),
        ));
    }
    if !r.still_up && r.note.trim().chars().count() < 5 {
        return Err(AppError::Unprocessable(
            "Say what you found (e.g. 'Post deleted' or 'Archived').".into(),
        ));
    }
    let over = today() >= claims::keep_up_until(on, days);
    let next = if !r.still_up {
        "taken_down"
    } else if over {
        "kept_up"
    } else {
        "live"
    };
    let mut tx = st.db.begin().await?;
    sqlx::query("INSERT INTO live_post_check (id, post_id, still_up, note, checked_by) VALUES ($1,$2,$3,$4,$5)")
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(r.still_up)
        .bind(r.note.trim())
        .bind(ctx.profile_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE live_post SET status = $2 WHERE id = $1")
        .bind(id)
        .bind(next)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        &format!("live_post.{next}"),
        &format!("deal:{deal}"),
        json!({ "post": id, "still_up": r.still_up }),
    )
    .await?;
    tx.commit().await?;
    if next == "taken_down" {
        crate::routes::notifications::deal(
            &st,
            deal,
            false,
            "live_post",
            "{other} reported your post was taken down early",
            r.note.trim(),
        )
        .await;
    }
    st.hub.publish(
        deal,
        "live_post.checked",
        json!({ "post": id, "status": next }),
    );
    Ok(Json(posts_json(&st, deal).await?))
}
