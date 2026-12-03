//! T31: two-way trust score endpoint, computed live from on-platform history.
use axum::{
    extract::{Path, State},
    Json,
};
use domain::trust::{score, TrustInputs};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::Authed,
    error::{AppError, AppResult},
    state::AppState,
};

pub async fn trust_json(st: &AppState, profile: Uuid) -> AppResult<Value> {
    #[allow(clippy::type_complexity)]
    let row: Option<(String, String, i64, i64, i64, i64, i64, i64, i64, Option<f64>)> = sqlx::query_as(
        "WITH me AS (SELECT id, role, verification_status FROM role_profile WHERE id = $1),
              d AS (SELECT id, status, (owner_profile = $1) AS owner FROM deal WHERE owner_profile = $1 OR provider_profile = $1)
         SELECT me.role, me.verification_status,
           CASE WHEN me.role = 'creator' THEN (SELECT count(*) FROM social_account WHERE profile_id = $1 AND ownership = 'verified')
                ELSE (SELECT count(*) FROM verification_item i JOIN organisation o ON o.id = i.org_id WHERE o.owner_profile = $1 AND i.status = 'verified')
                   + (SELECT count(*) FROM brand_link l JOIN organisation o ON o.id = l.org_id WHERE o.owner_profile = $1 AND l.ownership = 'verified') END,
           (SELECT count(*) FROM d WHERE status = 'completed'),
           (SELECT count(*) FROM d WHERE status = 'cancelled') + (SELECT count(*) FROM live_post lp JOIN d ON d.id = lp.deal_id WHERE NOT d.owner AND lp.status = 'taken_down'),
           (SELECT count(*) FROM milestone m JOIN d ON d.id = m.deal_id WHERE m.status = 'released'),
           (SELECT count(*) FROM dispute x JOIN milestone m ON m.id = x.milestone_id JOIN d ON d.id = m.deal_id),
           (SELECT count(*) FROM dispute x JOIN milestone m ON m.id = x.milestone_id JOIN d ON d.id = m.deal_id
              WHERE x.outcome IS NOT NULL AND CASE WHEN d.owner
                THEN x.outcome = 'release' OR (x.outcome = 'partial' AND x.release_bps >= 5000)
                ELSE x.outcome = 'refund' OR (x.outcome = 'partial' AND x.release_bps < 5000) END),
           (SELECT count(*) FROM rating WHERE ratee = $1),
           (SELECT avg(score)::float8 FROM rating WHERE ratee = $1)
         FROM me",
    )
    .bind(profile)
    .fetch_optional(&st.db)
    .await?;
    let (role, status, proofs, completed, cancelled, paid, disputes, lost, ratings, avg) =
        row.ok_or(AppError::NotFound)?;
    let t = score(&TrustInputs {
        verified: status == "approved",
        proofs,
        completed_deals: completed,
        cancelled_deals: cancelled,
        milestones_paid: paid,
        disputes,
        disputes_lost: lost,
        ratings,
        rating_avg: avg.unwrap_or(0.0),
    });
    Ok(json!({
        "profile_id": profile, "role": role, "score": t.score, "level": t.level, "new": t.new,
        "parts": t.parts.iter().map(|(k, p, m, r)| json!({ "key": k, "points": p, "max": m, "reason": r })).collect::<Vec<_>>(),
    }))
}

pub async fn get_trust(
    State(st): State<AppState>,
    _a: Authed,
    Path(profile): Path<Uuid>,
) -> AppResult<Json<Value>> {
    Ok(Json(trust_json(&st, profile).await?))
}
