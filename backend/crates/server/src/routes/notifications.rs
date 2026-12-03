//! T36: in-app notification centre. Events across the app drop a short note in the right person's inbox.
//! Sending never fails the action that caused it.
use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::AuthCtx,
    error::{AppError, AppResult},
    state::AppState,
};

/// Drop a note in one profile's inbox (and nudge any open tab). Errors are logged, never returned.
pub async fn send(
    st: &AppState,
    profile: Uuid,
    kind: &str,
    title: &str,
    body: &str,
    link: Option<String>,
) {
    let id = Uuid::now_v7();
    let r = sqlx::query("INSERT INTO notification (id, profile_id, kind, title, body, link) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(id)
        .bind(profile)
        .bind(kind)
        .bind(title)
        .bind(body)
        .bind(&link)
        .execute(&st.db)
        .await;
    match r {
        Ok(_) => st.hub.publish(
            profile,
            "notification",
            json!({ "id": id, "kind": kind, "title": title }),
        ),
        Err(e) => tracing::warn!(error = %e, kind, "notification not saved"),
    }
}

/// Display name for a profile: the organisation's name for brands, the person's name otherwise.
pub async fn name_of(st: &AppState, profile: Uuid) -> String {
    sqlx::query_scalar::<_, String>(
        "SELECT COALESCE(o.legal_name, a.display_name) FROM role_profile rp JOIN account a ON a.id = rp.account_id
         LEFT JOIN organisation o ON o.owner_profile = rp.id WHERE rp.id = $1",
    )
    .bind(profile)
    .fetch_optional(&st.db)
    .await
    .ok()
    .flatten()
    .unwrap_or_else(|| "Someone".into())
}

/// Notify one side of a deal; `{other}` in the title is replaced with the other side's name.
pub async fn deal(st: &AppState, deal: Uuid, to_owner: bool, kind: &str, title: &str, body: &str) {
    let parties: Option<(Uuid, Uuid)> =
        sqlx::query_as("SELECT owner_profile, provider_profile FROM deal WHERE id = $1")
            .bind(deal)
            .fetch_optional(&st.db)
            .await
            .ok()
            .flatten();
    let Some((owner, provider)) = parties else {
        return;
    };
    let (to, other) = if to_owner {
        (owner, provider)
    } else {
        (provider, owner)
    };
    let t = title.replace("{other}", &name_of(st, other).await);
    send(st, to, kind, &t, body, Some(format!("/deals/{deal}"))).await;
}

/// Notify whichever side of the deal did not act.
pub async fn deal_other(
    st: &AppState,
    deal_id: Uuid,
    actor: Uuid,
    kind: &str,
    title: &str,
    body: &str,
) {
    let owner: Option<Uuid> = sqlx::query_scalar("SELECT owner_profile FROM deal WHERE id = $1")
        .bind(deal_id)
        .fetch_optional(&st.db)
        .await
        .ok()
        .flatten();
    if let Some(o) = owner {
        deal(st, deal_id, o != actor, kind, title, body).await;
    }
}

/// Deal side of a milestone.
pub async fn milestone(
    st: &AppState,
    milestone: Uuid,
    to_owner: bool,
    kind: &str,
    title: &str,
    body: &str,
) {
    let d: Option<Uuid> = sqlx::query_scalar("SELECT deal_id FROM milestone WHERE id = $1")
        .bind(milestone)
        .fetch_optional(&st.db)
        .await
        .ok()
        .flatten();
    if let Some(d) = d {
        deal(st, d, to_owner, kind, title, body).await;
    }
}

#[derive(Deserialize)]
pub struct ListQ {
    pub unread: Option<bool>,
}

pub async fn list(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Query(q): Query<ListQ>,
) -> AppResult<Json<Value>> {
    #[allow(clippy::type_complexity)]
    let rows: Vec<(
        Uuid,
        String,
        String,
        String,
        Option<String>,
        Option<chrono::DateTime<chrono::Utc>>,
        chrono::DateTime<chrono::Utc>,
    )> = sqlx::query_as(
        "SELECT id, kind, title, body, link, read_at, created_at FROM notification
         WHERE profile_id = $1 AND (NOT $2 OR read_at IS NULL) ORDER BY created_at DESC LIMIT 50",
    )
    .bind(ctx.profile_id)
    .bind(q.unread.unwrap_or(false))
    .fetch_all(&st.db)
    .await?;
    let unread: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM notification WHERE profile_id = $1 AND read_at IS NULL",
    )
    .bind(ctx.profile_id)
    .fetch_one(&st.db)
    .await?;
    Ok(Json(json!({
        "unread": unread,
        "items": rows.into_iter().map(|(id, k, t, b, l, r, at)| json!({ "id": id, "kind": k, "title": t, "body": b, "link": l, "read": r.is_some(), "created_at": at })).collect::<Vec<_>>(),
    })))
}

pub async fn unread_count(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    let unread: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM notification WHERE profile_id = $1 AND read_at IS NULL",
    )
    .bind(ctx.profile_id)
    .fetch_one(&st.db)
    .await?;
    Ok(Json(json!({ "unread": unread })))
}

pub async fn mark_read(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let n = sqlx::query("UPDATE notification SET read_at = COALESCE(read_at, now()) WHERE id = $1 AND profile_id = $2")
        .bind(id)
        .bind(ctx.profile_id)
        .execute(&st.db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }
    unread_count(State(st), ctx).await
}

pub async fn mark_all_read(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    sqlx::query(
        "UPDATE notification SET read_at = now() WHERE profile_id = $1 AND read_at IS NULL",
    )
    .bind(ctx.profile_id)
    .execute(&st.db)
    .await?;
    Ok(Json(json!({ "unread": 0 })))
}
