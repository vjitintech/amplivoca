//! Ratings after verified completion, and reputation summaries.
use axum::{
    extract::{Path, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::AuthCtx,
    error::{AppError, AppResult},
    routes::deal_room::{deal_view, ensure_party, load_deal},
    state::AppState,
};

#[derive(Deserialize)]
pub struct RateReq {
    pub score: i32,
    #[serde(default)]
    pub comment: String,
}

pub async fn rate(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Json(r): Json<RateReq>,
) -> AppResult<Json<Value>> {
    let d = load_deal(&st.db, id, false).await?;
    ensure_party(&d, ctx.profile_id)?;
    if d.status != "completed" {
        return Err(AppError::Conflict(
            "Ratings open once the deal is completed.".into(),
        ));
    }
    if !(1..=5).contains(&r.score) {
        return Err(AppError::Unprocessable("Score must be 1 to 5.".into()));
    }
    if r.comment.chars().count() > 600 {
        return Err(AppError::Unprocessable(
            "Comment must be 600 characters or fewer.".into(),
        ));
    }
    let ratee = if d.owner == ctx.profile_id {
        d.provider
    } else {
        d.owner
    };
    sqlx::query(
        "INSERT INTO rating (id, deal_id, rater, ratee, score, comment) VALUES ($1,$2,$3,$4,$5,$6)",
    )
    .bind(Uuid::now_v7())
    .bind(id)
    .bind(ctx.profile_id)
    .bind(ratee)
    .bind(r.score)
    .bind(r.comment.trim())
    .execute(&st.db)
    .await
    .map_err(|e| match AppError::from(e) {
        AppError::Conflict(_) => AppError::Conflict("You have already rated this deal.".into()),
        o => o,
    })?;
    st.hub
        .publish(id, "deal.rated", json!({ "rater": ctx.profile_id }));
    deal_view(&st, id, ctx.profile_id).await.map(Json)
}

/// Reputation built only from completed, evidence-backed engagements.
pub async fn reputation(
    State(st): State<AppState>,
    _ctx: AuthCtx,
    Path(profile): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let (avg, n): (Option<f64>, i64) =
        sqlx::query_as("SELECT avg(score)::float8, count(*) FROM rating WHERE ratee = $1")
            .bind(profile)
            .fetch_one(&st.db)
            .await?;
    let (completed, disputed, total): (i64, i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE status = 'completed'),
                count(*) FILTER (WHERE EXISTS (SELECT 1 FROM milestone m JOIN dispute x ON x.milestone_id = m.id WHERE m.deal_id = deal.id)),
                count(*)
         FROM deal WHERE owner_profile = $1 OR provider_profile = $1",
    )
    .bind(profile)
    .fetch_one(&st.db)
    .await?;
    let recent: Vec<(i32, String, chrono::DateTime<chrono::Utc>)> =
        sqlx::query_as("SELECT score, comment, created_at FROM rating WHERE ratee = $1 AND comment <> '' ORDER BY created_at DESC LIMIT 5").bind(profile).fetch_all(&st.db).await?;
    Ok(Json(json!({
        "profile_id": profile, "rating": { "average": avg.map(|a| (a * 10.0).round() / 10.0), "count": n },
        "deals": { "total": total, "completed": completed, "with_dispute": disputed },
        "completion_rate": if total > 0 { Some((completed as f64 / total as f64 * 100.0).round()) } else { None },
        "recent": recent.into_iter().map(|(s, c, at)| json!({ "score": s, "comment": c, "at": at })).collect::<Vec<_>>()
    })))
}
