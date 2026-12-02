use axum::{extract::State, Json};
use serde_json::{json, Value};

use crate::{error::AppResult, state::AppState};

pub async fn health(State(st): State<AppState>) -> AppResult<Json<Value>> {
    let one: i32 = sqlx::query_scalar("SELECT 1").fetch_one(&st.db).await?;
    Ok(Json(json!({
        "status": "ok",
        "database": if one == 1 { "ok" } else { "degraded" },
        "version": env!("CARGO_PKG_VERSION"),
        "service": "ubgm-api"
    })))
}

/// Public fee preview so the UI can show the three money lines before sign-in.
#[derive(serde::Deserialize)]
pub struct FeeQuery {
    pub amount: i64,
    pub fee_bps: Option<i64>,
}

pub async fn fee_preview(
    axum::extract::Query(q): axum::extract::Query<FeeQuery>,
) -> AppResult<Json<Value>> {
    let b =
        shared_kernel::fee_breakdown(shared_kernel::Money(q.amount), q.fee_bps.unwrap_or(1000))?;
    Ok(Json(json!({
        "base": b.base.0, "platform_fee": b.platform_fee.0, "gst": b.gst.0, "total_charged": b.total_charged.0,
        "display": { "base": b.base.format_inr(), "platform_fee": b.platform_fee.format_inr(), "gst": b.gst.format_inr(), "total_charged": b.total_charged.format_inr() }
    })))
}
