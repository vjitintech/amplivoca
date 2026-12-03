//! T28: one-click rehire. A brand that completed a deal with a creator on Amplivoca can start a
//! new deal with them directly, at a lower platform fee for repeat work.
use axum::{
    extract::{Path, State},
    Json,
};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    audit,
    auth::AuthCtx,
    error::{AppError, AppResult},
    routes::deal_room::load_deal,
    state::AppState,
};

pub const STANDARD_FEE_BPS: i32 = 1000;
pub const REPEAT_FEE_BPS: i32 = 800;

pub async fn rehire(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    ctx.require(&["business"])?;
    ctx.require_approved()?;
    crate::routes::brands::require_current(&st, ctx.profile_id).await?;
    let d = load_deal(&st.db, id, false)
        .await
        .map_err(|_| AppError::NotFound)?;
    if d.owner != ctx.profile_id {
        return Err(AppError::NotFound);
    }
    if d.division != "a" {
        return Err(AppError::Unprocessable(
            "Rehire works for creator deals.".into(),
        ));
    }
    if d.status != "completed" {
        return Err(AppError::Conflict(
            "You can rehire once this deal is completed.".into(),
        ));
    }
    let creator_ok: Option<String> = sqlx::query_scalar(
        "SELECT rp.verification_status FROM role_profile rp JOIN account a ON a.id = rp.account_id WHERE rp.id = $1 AND a.status = 'active'",
    )
    .bind(d.provider)
    .fetch_optional(&st.db)
    .await?;
    if creator_ok.as_deref() != Some("approved") {
        return Err(AppError::Conflict(
            "This creator isn't available for new deals right now.".into(),
        ));
    }
    let open: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM deal WHERE rehire_of = $1 AND status NOT IN ('completed','cancelled') LIMIT 1",
    )
    .bind(id)
    .fetch_optional(&st.db)
    .await?;
    if let Some(existing) = open {
        return Ok(Json(
            json!({ "deal_id": existing, "fee_bps": REPEAT_FEE_BPS, "existing": true }),
        ));
    }
    let base: String = sqlx::query_scalar(
        "SELECT COALESCE(d.title, b.title, 'Creator deal') FROM deal d LEFT JOIN invitation i ON i.id = d.source_id LEFT JOIN brief b ON b.id = i.brief_id WHERE d.id = $1",
    )
    .bind(id)
    .fetch_one(&st.db)
    .await?;
    let base = base.trim_end_matches(" (repeat)").to_string();
    let new_id = Uuid::now_v7();
    let mut tx = st.db.begin().await?;
    sqlx::query(
        "INSERT INTO deal (id, division, source_id, owner_profile, provider_profile, fee_bps, title, rehire_of) VALUES ($1,'a',$2,$3,$4,$5,$6,$7)",
    )
    .bind(new_id)
    .bind(Uuid::now_v7())
    .bind(d.owner)
    .bind(d.provider)
    .bind(REPEAT_FEE_BPS)
    .bind(format!("{base} (repeat)"))
    .bind(id)
    .execute(&mut *tx)
    .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "deal.rehired",
        &format!("deal:{new_id}"),
        json!({ "from": id, "fee_bps": REPEAT_FEE_BPS }),
    )
    .await?;
    tx.commit().await?;
    st.hub
        .publish(new_id, "deal.created", json!({ "deal_id": new_id }));
    Ok(Json(
        json!({ "deal_id": new_id, "fee_bps": REPEAT_FEE_BPS, "existing": false }),
    ))
}
