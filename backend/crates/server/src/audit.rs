//! Append-only, hash-chained audit log. Each row's hash covers the previous hash,
//! so any edit or deletion breaks verification.
use chrono::{SubsecRound, Utc};
use serde_json::Value;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::auth::sha256_hex;
use crate::error::AppResult;

pub const GENESIS: &str = "genesis";

pub fn link_hash(prev: &str, action: &str, subject: &str, detail: &Value, at: &str) -> String {
    sha256_hex(&format!("{prev}|{action}|{subject}|{detail}|{at}"))
}

pub async fn record(
    tx: &mut Transaction<'_, Postgres>,
    actor: Option<Uuid>,
    action: &str,
    subject: &str,
    detail: Value,
) -> AppResult<()> {
    // Serialise writers so the chain is linear.
    sqlx::query("SELECT pg_advisory_xact_lock(7343)")
        .execute(&mut **tx)
        .await?;
    let prev: Option<String> =
        sqlx::query_scalar("SELECT hash FROM audit_event ORDER BY id DESC LIMIT 1")
            .fetch_optional(&mut **tx)
            .await?;
    let prev = prev.unwrap_or_else(|| GENESIS.into());
    let at = Utc::now().trunc_subsecs(6);
    let hash = link_hash(&prev, action, subject, &detail, &at.to_rfc3339());
    sqlx::query("INSERT INTO audit_event (actor, action, subject, detail, prev_hash, hash, created_at) VALUES ($1,$2,$3,$4,$5,$6,$7)")
        .bind(actor)
        .bind(action)
        .bind(subject)
        .bind(&detail)
        .bind(&prev)
        .bind(&hash)
        .bind(at)
        .execute(&mut **tx)
        .await?;
    Ok(())
}
