//! T37: prepaid wallet (simulated). Brands top up once, then fund milestones and incentive pools instantly from the
//! balance. Refunds can be moved into the wallet and the balance can be withdrawn. All movements are ledger postings.
use axum::{body::Bytes, extract::State, Json};
use domain::ledger::Line;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::{
    audit,
    auth::AuthCtx,
    error::{AppError, AppResult},
    routes::payments::{post as post_ledger, MockProvider, PaymentProvider},
    state::AppState,
};

pub const MIN_TOPUP: i64 = 50_000; // ₹500
pub const MAX_TOPUP: i64 = 100_000_000; // ₹10,00,000

pub fn account(profile: Uuid) -> String {
    format!("wallet:{profile}")
}

fn line(a: &str, d: i64, c: i64) -> Line {
    Line {
        account: a.to_string(),
        debit: d,
        credit: c,
    }
}

/// Where the money for a payment comes from: the payment partner (default) or the prepaid wallet.
#[derive(Deserialize, Default)]
pub struct PaySource {
    #[serde(default)]
    pub source: Option<String>,
}

pub fn wants_wallet(body: &Bytes) -> AppResult<bool> {
    if body.is_empty() {
        return Ok(false);
    }
    let s: PaySource = serde_json::from_slice(body).unwrap_or_default();
    match s.source.as_deref() {
        None | Some("") | Some("partner") => Ok(false),
        Some("wallet") => Ok(true),
        Some(_) => Err(AppError::Unprocessable(
            "Pay with 'partner' or 'wallet'.".into(),
        )),
    }
}

async fn balance_of(tx: &mut Transaction<'_, Postgres>, acc: &str) -> AppResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT COALESCE(sum(credit) - sum(debit), 0)::bigint FROM ledger_entry WHERE account = $1",
    )
    .bind(acc)
    .fetch_one(&mut **tx)
    .await?)
}

/// Lock the wallet for this transaction and check it covers `amount`.
pub async fn reserve(
    tx: &mut Transaction<'_, Postgres>,
    profile: Uuid,
    amount: i64,
) -> AppResult<String> {
    let acc = account(profile);
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(&acc)
        .execute(&mut **tx)
        .await?;
    let bal = balance_of(tx, &acc).await?;
    if bal < amount {
        return Err(AppError::Conflict(format!(
            "Your wallet has ₹{} but this needs ₹{}. Top up or pay by card/UPI instead.",
            bal / 100,
            (amount + 99) / 100
        )));
    }
    Ok(acc)
}

/// Debit side for funding: the partner clearing account or the wallet.
pub async fn funding_account(
    tx: &mut Transaction<'_, Postgres>,
    profile: Uuid,
    amount: i64,
    wallet: bool,
) -> AppResult<String> {
    if wallet {
        reserve(tx, profile, amount).await
    } else {
        Ok("partner:clearing".into())
    }
}

async fn wallet_json(st: &AppState, profile: Uuid) -> AppResult<Value> {
    let acc = account(profile);
    let (bal, refunds): (i64, i64) = sqlx::query_as(
        "SELECT COALESCE((SELECT sum(credit) - sum(debit) FROM ledger_entry WHERE account = $1), 0)::bigint,
                COALESCE((SELECT sum(credit) - sum(debit) FROM ledger_entry WHERE account = $2), 0)::bigint",
    )
    .bind(&acc)
    .bind(format!("refund:{profile}"))
    .fetch_one(&st.db)
    .await?;
    let rows: Vec<(String, String, i64, i64, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "SELECT t.kind, t.reference, e.debit, e.credit, t.created_at FROM ledger_entry e JOIN ledger_txn t ON t.id = e.txn_id
         WHERE e.account = $1 ORDER BY t.created_at DESC, e.id DESC LIMIT 50",
    )
    .bind(&acc)
    .fetch_all(&st.db)
    .await?;
    let label = |kind: &str, r: &str| match kind {
        "topup" => "Top-up".to_string(),
        "withdraw" => "Withdrawn to bank".to_string(),
        "refund_to_wallet" => "Refunds moved to wallet".to_string(),
        "fund" if r.starts_with("campaign:") => "Funded a campaign incentive pool".to_string(),
        "fund" => "Paid into a milestone (held until approved)".to_string(),
        k => k.replace('_', " "),
    };
    Ok(json!({
        "balance": bal, "refunds_due": refunds, "min_topup": MIN_TOPUP, "max_topup": MAX_TOPUP, "simulated": true,
        "history": rows.into_iter().map(|(k, r, d, c, at)| json!({ "label": label(&k, &r), "kind": k, "reference": r, "amount": c - d, "at": at })).collect::<Vec<_>>(),
    }))
}

fn brand_only(ctx: &AuthCtx) -> AppResult<()> {
    ctx.require(&["business"])
}

pub async fn get(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    brand_only(&ctx)?;
    Ok(Json(wallet_json(&st, ctx.profile_id).await?))
}

#[derive(Deserialize)]
pub struct AmountReq {
    pub amount: i64,
    /// Client-made key so a double tap tops up once.
    pub request_id: Option<String>,
}

pub async fn top_up(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Json(r): Json<AmountReq>,
) -> AppResult<Json<Value>> {
    brand_only(&ctx)?;
    if !(MIN_TOPUP..=MAX_TOPUP).contains(&r.amount) {
        return Err(AppError::Unprocessable(
            "Top up between ₹500 and ₹10,00,000.".into(),
        ));
    }
    let key = format!(
        "topup:{}:{}",
        ctx.profile_id,
        r.request_id
            .as_deref()
            .map(str::to_string)
            .unwrap_or_else(|| Uuid::now_v7().to_string())
    );
    let mut tx = st.db.begin().await?;
    let hold = MockProvider.create_hold(&key, shared_kernel::Money(r.amount));
    post_ledger(
        &mut tx,
        "topup",
        &hold,
        &key,
        &[
            line("partner:clearing", r.amount, 0),
            line(&account(ctx.profile_id), 0, r.amount),
        ],
    )
    .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "wallet.topped_up",
        &format!("profile:{}", ctx.profile_id),
        json!({ "amount": r.amount }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(wallet_json(&st, ctx.profile_id).await?))
}

pub async fn withdraw(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Json(r): Json<AmountReq>,
) -> AppResult<Json<Value>> {
    brand_only(&ctx)?;
    if r.amount <= 0 {
        return Err(AppError::Unprocessable(
            "Enter an amount to withdraw.".into(),
        ));
    }
    let mut tx = st.db.begin().await?;
    let acc = reserve(&mut tx, ctx.profile_id, r.amount).await?;
    let key = format!("withdraw:{}:{}", ctx.profile_id, Uuid::now_v7());
    post_ledger(
        &mut tx,
        "withdraw",
        &format!("profile:{}", ctx.profile_id),
        &key,
        &[
            line(&acc, r.amount, 0),
            line("partner:clearing", 0, r.amount),
        ],
    )
    .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "wallet.withdrawn",
        &format!("profile:{}", ctx.profile_id),
        json!({ "amount": r.amount }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(wallet_json(&st, ctx.profile_id).await?))
}

/// Move all refunds due (from cancelled or disputed milestones) into the wallet in one step.
pub async fn claim_refunds(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    brand_only(&ctx)?;
    let mut tx = st.db.begin().await?;
    let refund = format!("refund:{}", ctx.profile_id);
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1))")
        .bind(&refund)
        .execute(&mut *tx)
        .await?;
    let due = balance_of(&mut tx, &refund).await?;
    if due <= 0 {
        return Err(AppError::Conflict("There are no refunds to move.".into()));
    }
    let key = format!("refund-to-wallet:{}:{}", ctx.profile_id, Uuid::now_v7());
    post_ledger(
        &mut tx,
        "refund_to_wallet",
        &format!("profile:{}", ctx.profile_id),
        &key,
        &[
            line(&refund, due, 0),
            line(&account(ctx.profile_id), 0, due),
        ],
    )
    .await?;
    tx.commit().await?;
    Ok(Json(wallet_json(&st, ctx.profile_id).await?))
}
