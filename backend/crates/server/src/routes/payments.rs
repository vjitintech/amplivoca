//! Payments: partner-held funds (mock provider in dev), milestone funding, evidence, approval and payouts,
//! all mirrored in a double-entry ledger.
use axum::{
    body::Bytes,
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use domain::{
    deal::{deal_next, milestone_next},
    ledger::{self, Accounts, Line},
};
use hmac::{Hmac, Mac};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::Sha256;
use shared_kernel::Money;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::{
    audit,
    auth::{sha256_hex, AuthCtx},
    error::{AppError, AppResult},
    routes::deal_room::{deal_view, ensure_party, load_deal, DealRow},
    state::AppState,
};

/// Payment partner abstraction. The mock captures instantly; Razorpay/Cashfree adapters replace it later.
pub trait PaymentProvider {
    fn create_hold(&self, reference: &str, amount: Money) -> String;
    fn release(&self, hold: &str, amount: Money) -> String;
}
pub struct MockProvider;
impl PaymentProvider for MockProvider {
    fn create_hold(&self, reference: &str, amount: Money) -> String {
        format!("mock_hold_{}_{}", &sha256_hex(reference)[..10], amount.0)
    }
    fn release(&self, hold: &str, amount: Money) -> String {
        format!("mock_rel_{}_{}", &sha256_hex(hold)[..10], amount.0)
    }
}

pub fn accounts(milestone: Uuid, d: &DealRow) -> (String, String, String) {
    (
        format!("escrow:{milestone}"),
        format!("payable:{}", d.provider),
        format!("refund:{}", d.owner),
    )
}

pub async fn fee_bps_for(tx: &mut Transaction<'_, Postgres>, d: &DealRow) -> AppResult<i64> {
    if d.division == "b" {
        let bps: Option<i32> =
            sqlx::query_scalar("SELECT platform_fee_bps FROM campaign WHERE id = $1")
                .bind(d.source_id)
                .fetch_optional(&mut **tx)
                .await?;
        Ok(bps.unwrap_or(1000) as i64)
    } else {
        // T28: repeat hires carry a lower fee stored on the deal.
        let bps: Option<i32> = sqlx::query_scalar(
            "SELECT fee_bps FROM deal WHERE source_id = $1 AND division = 'a' LIMIT 1",
        )
        .bind(d.source_id)
        .fetch_optional(&mut **tx)
        .await?
        .flatten();
        Ok(bps.unwrap_or(1000) as i64)
    }
}

/// Writes one balanced transaction. Idempotent: repeating the same key returns the original txn.
pub async fn post(
    tx: &mut Transaction<'_, Postgres>,
    kind: &str,
    reference: &str,
    key: &str,
    lines: &[Line],
) -> AppResult<Uuid> {
    if !ledger::balanced(lines) {
        return Err(AppError::Internal(format!("unbalanced ledger txn {key}")));
    }
    if let Some(id) =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM ledger_txn WHERE idempotency_key = $1")
            .bind(key)
            .fetch_optional(&mut **tx)
            .await?
    {
        return Ok(id);
    }
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO ledger_txn (id, kind, reference, idempotency_key) VALUES ($1,$2,$3,$4)",
    )
    .bind(id)
    .bind(kind)
    .bind(reference)
    .bind(key)
    .execute(&mut **tx)
    .await?;
    for l in lines {
        let kind = match l.account.split(':').next().unwrap_or("") {
            "partner" => "asset",
            "platform" => "revenue",
            _ => "liability",
        };
        sqlx::query(
            "INSERT INTO ledger_account (code, kind) VALUES ($1,$2) ON CONFLICT DO NOTHING",
        )
        .bind(&l.account)
        .bind(kind)
        .execute(&mut **tx)
        .await?;
        sqlx::query(
            "INSERT INTO ledger_entry (txn_id, account, debit, credit) VALUES ($1,$2,$3,$4)",
        )
        .bind(id)
        .bind(&l.account)
        .bind(l.debit)
        .bind(l.credit)
        .execute(&mut **tx)
        .await?;
    }
    Ok(id)
}

pub struct MilestoneRow {
    pub deal_id: Uuid,
    pub amount: i64,
    pub status: String,
    pub deadline: Option<chrono::DateTime<chrono::Utc>>,
}

pub async fn lock_milestone(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
) -> AppResult<MilestoneRow> {
    let r: (Uuid, i64, String, Option<chrono::DateTime<chrono::Utc>>) = sqlx::query_as(
        "SELECT deal_id, amount, status, review_deadline FROM milestone WHERE id = $1 FOR UPDATE",
    )
    .bind(id)
    .fetch_one(&mut **tx)
    .await?;
    Ok(MilestoneRow {
        deal_id: r.0,
        amount: r.1,
        status: r.2,
        deadline: r.3,
    })
}

pub async fn set_deal_status(
    tx: &mut Transaction<'_, Postgres>,
    st: &AppState,
    deal: Uuid,
    from: &str,
    event: &'static str,
) -> AppResult<String> {
    let to = deal_next(from, event)?;
    if to != from {
        sqlx::query("UPDATE deal SET status = $2 WHERE id = $1")
            .bind(deal)
            .bind(to)
            .execute(&mut **tx)
            .await?;
        st.hub.publish(
            deal,
            "deal.status_changed",
            json!({ "from": from, "to": to }),
        );
    }
    Ok(to.to_string())
}

/// Settles a submitted/disputed milestone: share_bps to the provider, the rest refunded. Completes the deal when everything is settled.
pub async fn settle_milestone(
    tx: &mut Transaction<'_, Postgres>,
    st: &AppState,
    mid: Uuid,
    share_bps: i64,
    event: &'static str,
    attempt: &str,
) -> AppResult<()> {
    let m = lock_milestone(tx, mid).await?;
    let d = load_deal(&mut **tx, m.deal_id, true).await?;
    let next = milestone_next(&m.status, event)?;
    let bps = fee_bps_for(tx, &d).await?;
    let (escrow, payable, refund) = accounts(mid, &d);
    let lines = ledger::settle(
        Money(m.amount),
        bps,
        share_bps,
        &Accounts {
            escrow: &escrow,
            provider_payable: &payable,
            owner_refund: &refund,
        },
    )?;
    post(
        tx,
        if share_bps == 0 { "refund" } else { "release" },
        &format!("milestone:{mid}"),
        &format!("settle:{mid}:{attempt}"),
        &lines,
    )
    .await?;
    let _ = MockProvider.release(&format!("milestone:{mid}"), Money(m.amount));
    let credited = |acc: &str| {
        lines
            .iter()
            .filter(|l| l.account == acc && l.credit > 0)
            .map(|l| l.credit)
            .sum::<i64>()
    };
    crate::routes::invoices::issue_for_settlement(
        tx,
        m.deal_id,
        mid,
        d.owner,
        d.provider,
        credited(&payable),
        credited("platform:fees"),
        credited("tax:gst"),
    )
    .await?;
    sqlx::query("UPDATE milestone SET status = $2 WHERE id = $1")
        .bind(mid)
        .bind(next)
        .execute(&mut **tx)
        .await?;
    st.hub.publish(
        m.deal_id,
        "milestone.status_changed",
        json!({ "milestone_id": mid, "from": m.status, "to": next }),
    );
    let open: i64 = sqlx::query_scalar("SELECT count(*) FROM milestone WHERE deal_id = $1 AND status NOT IN ('released','refunded')").bind(m.deal_id).fetch_one(&mut **tx).await?;
    let mut status = d.status.clone();
    if status == "disputed" {
        let disputed: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM milestone WHERE deal_id = $1 AND status = 'disputed'",
        )
        .bind(m.deal_id)
        .fetch_one(&mut **tx)
        .await?;
        if disputed == 0 {
            status = set_deal_status(tx, st, m.deal_id, &status, "dispute_closed").await?;
        }
    }
    if open == 0 && status != "disputed" {
        set_deal_status(tx, st, m.deal_id, &status, "all_settled").await?;
    }
    Ok(())
}

pub async fn fund(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(mid): Path<Uuid>,
    body: Bytes,
) -> AppResult<Json<Value>> {
    let from_wallet = crate::routes::wallet::wants_wallet(&body)?;
    let mut tx = st.db.begin().await?;
    let m = lock_milestone(&mut tx, mid).await?;
    let d = load_deal(&mut *tx, m.deal_id, true).await?;
    ensure_party(&d, ctx.profile_id)?;
    if d.owner != ctx.profile_id {
        return Err(AppError::Forbidden(
            "Only the paying party can fund a milestone.".into(),
        ));
    }
    let next = milestone_next(&m.status, "fund")?;
    let bps = fee_bps_for(&mut tx, &d).await?;
    let (escrow, payable, refund) = accounts(mid, &d);
    let (fees, lines) = ledger::fund(
        Money(m.amount),
        bps,
        &Accounts {
            escrow: &escrow,
            provider_payable: &payable,
            owner_refund: &refund,
        },
    )?;
    let source =
        crate::routes::wallet::funding_account(&mut tx, d.owner, fees.total_charged.0, from_wallet)
            .await?;
    let lines: Vec<Line> = lines
        .into_iter()
        .map(|l| {
            if l.account == "partner:clearing" {
                Line {
                    account: source.clone(),
                    ..l
                }
            } else {
                l
            }
        })
        .collect();
    let hold = if from_wallet {
        format!("wallet:{mid}")
    } else {
        MockProvider.create_hold(&format!("milestone:{mid}"), fees.total_charged)
    };
    post(&mut tx, "fund", &hold, &format!("fund:{mid}"), &lines).await?;
    sqlx::query("UPDATE milestone SET status = $2 WHERE id = $1")
        .bind(mid)
        .bind(next)
        .execute(&mut *tx)
        .await?;
    if d.status == "terms_agreed" {
        set_deal_status(&mut tx, &st, d_id(&m), &d.status, "funded").await?;
    }
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "milestone.funded",
        &format!("milestone:{mid}"),
        json!({ "charged": fees.total_charged.0, "hold": hold, "source": if from_wallet { "wallet" } else { "partner" } }),
    )
    .await?;
    tx.commit().await?;
    crate::routes::notifications::milestone(
        &st,
        mid,
        false,
        "payment",
        "{other} has put the payment on hold",
        "The money for this milestone is held safely. You can start the work.",
    )
    .await;
    st.hub.publish(
        m.deal_id,
        "milestone.status_changed",
        json!({ "milestone_id": mid, "from": m.status, "to": next }),
    );
    deal_view(&st, m.deal_id, ctx.profile_id).await.map(Json)
}

fn d_id(m: &MilestoneRow) -> Uuid {
    m.deal_id
}

#[derive(Deserialize)]
pub struct EvidenceReq {
    pub description: String,
    pub url: Option<String>,
}

pub async fn submit_evidence(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(mid): Path<Uuid>,
    Json(r): Json<EvidenceReq>,
) -> AppResult<Json<Value>> {
    if r.description.trim().len() < 10 {
        return Err(AppError::Unprocessable(
            "Describe what was delivered (at least 10 characters).".into(),
        ));
    }
    if let Some(u) = &r.url {
        if !u.starts_with("https://") {
            return Err(AppError::Unprocessable(
                "Evidence links must start with https://".into(),
            ));
        }
    }
    let mut tx = st.db.begin().await?;
    let m = lock_milestone(&mut tx, mid).await?;
    let d = load_deal(&mut *tx, m.deal_id, true).await?;
    ensure_party(&d, ctx.profile_id)?;
    if d.provider != ctx.profile_id {
        return Err(AppError::Forbidden(
            "Only the delivering party can submit evidence.".into(),
        ));
    }
    let next = milestone_next(&m.status, "submit")?;
    let hash = sha256_hex(&format!(
        "{}|{}",
        r.description.trim().to_lowercase(),
        r.url.clone().unwrap_or_default().trim()
    ));
    let dup: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM evidence_item e JOIN milestone m ON m.id = e.milestone_id WHERE m.deal_id = $1 AND e.content_hash = $2)")
        .bind(m.deal_id)
        .bind(&hash)
        .fetch_one(&mut *tx)
        .await?;
    if dup {
        return Err(AppError::Unprocessable(
            "This evidence was already submitted for another milestone.".into(),
        ));
    }
    sqlx::query("INSERT INTO evidence_item (id, milestone_id, submitted_by, description, url, content_hash) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(Uuid::now_v7())
        .bind(mid)
        .bind(ctx.profile_id)
        .bind(r.description.trim())
        .bind(r.url.as_deref().map(str::trim))
        .bind(&hash)
        .execute(&mut *tx)
        .await?;
    let days: i32 = sqlx::query_scalar(
        "SELECT review_days FROM terms_version WHERE deal_id = $1 ORDER BY version DESC LIMIT 1",
    )
    .bind(m.deal_id)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("UPDATE milestone SET status = $2, review_deadline = now() + make_interval(days => $3) WHERE id = $1").bind(mid).bind(next).bind(days).execute(&mut *tx).await?;
    if matches!(d.status.as_str(), "funded" | "in_progress") {
        set_deal_status(&mut tx, &st, m.deal_id, &d.status, "evidence_submitted").await?;
    }
    tx.commit().await?;
    crate::routes::notifications::milestone(
        &st,
        mid,
        true,
        "work",
        "{other} submitted work for review",
        "Approve it to release the payment, or raise a dispute within the review window.",
    )
    .await;
    st.hub.publish(
        m.deal_id,
        "milestone.status_changed",
        json!({ "milestone_id": mid, "from": m.status, "to": next }),
    );
    deal_view(&st, m.deal_id, ctx.profile_id).await.map(Json)
}

pub async fn approve(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(mid): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let mut tx = st.db.begin().await?;
    let m = lock_milestone(&mut tx, mid).await?;
    let d = load_deal(&mut *tx, m.deal_id, false).await?;
    ensure_party(&d, ctx.profile_id)?;
    if d.owner != ctx.profile_id {
        return Err(AppError::Forbidden(
            "Only the paying party can approve.".into(),
        ));
    }
    settle_milestone(&mut tx, &st, mid, 10_000, "approve", "1").await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "milestone.approved",
        &format!("milestone:{mid}"),
        json!({}),
    )
    .await?;
    tx.commit().await?;
    crate::routes::notifications::milestone(
        &st,
        mid,
        false,
        "payment",
        "{other} approved your work — payment released",
        "See your payout statement under Payouts.",
    )
    .await;
    deal_view(&st, m.deal_id, ctx.profile_id).await.map(Json)
}

/// Money lines for one milestone, derived from the ledger (never stored as editable numbers).
pub async fn milestone_money(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(mid): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let (deal_id, amount): (Uuid, i64) =
        sqlx::query_as("SELECT deal_id, amount FROM milestone WHERE id = $1")
            .bind(mid)
            .fetch_one(&st.db)
            .await?;
    let d = load_deal(&st.db, deal_id, false).await?;
    if ctx.role != "admin" {
        ensure_party(&d, ctx.profile_id)?;
    }
    let mut tx = st.db.begin().await?;
    let bps = fee_bps_for(&mut tx, &d).await?;
    tx.commit().await?;
    let f = shared_kernel::fee_breakdown(Money(amount), bps)?;
    let (escrow, payable, refund) = accounts(mid, &d);
    let sums: Vec<(String, i64, i64)> = sqlx::query_as(
        "SELECT e.account, sum(e.debit)::bigint, sum(e.credit)::bigint FROM ledger_entry e JOIN ledger_txn t ON t.id = e.txn_id
         WHERE t.reference LIKE '%' || $1 || '%' OR t.idempotency_key LIKE '%' || $1 GROUP BY e.account",
    )
    .bind(mid.to_string())
    .fetch_all(&st.db)
    .await?;
    let get = |acc: &str, credit: bool| {
        sums.iter()
            .filter(|(a, _, _)| a == acc)
            .map(|(_, d, c)| if credit { *c } else { *d })
            .sum::<i64>()
    };
    let funded = get(&escrow, true);
    let held = funded - get(&escrow, false);
    Ok(Json(json!({
        "milestone_id": mid, "base": amount, "fee_bps": bps, "platform_fee": f.platform_fee.0, "gst": f.gst.0, "total_charged": f.total_charged.0,
        "funded": funded, "held": held, "released_to_provider": get(&payable, true), "refunded_to_owner": get(&refund, true),
        "fees_earned": get("platform:fees", true), "gst_collected": get("tax:gst", true),
    })))
}

pub async fn admin_ledger(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    ctx.require(&["admin"])?;
    let rows: Vec<(String, String, i64, i64)> = sqlx::query_as(
        "SELECT a.code, a.kind, COALESCE(sum(e.debit),0)::bigint, COALESCE(sum(e.credit),0)::bigint
         FROM ledger_account a LEFT JOIN ledger_entry e ON e.account = a.code GROUP BY a.code, a.kind ORDER BY a.code",
    )
    .fetch_all(&st.db)
    .await?;
    let (td, tc): (i64, i64) = rows.iter().fold((0, 0), |(d, c), r| (d + r.2, c + r.3));
    let by_kind = |prefix: &str| {
        rows.iter()
            .filter(|r| r.0.starts_with(prefix))
            .map(|r| r.3 - r.2)
            .sum::<i64>()
    };
    let txns: i64 = sqlx::query_scalar("SELECT count(*) FROM ledger_txn")
        .fetch_one(&st.db)
        .await?;
    Ok(Json(json!({
        "trial_balance": { "debits": td, "credits": tc, "balanced": td == tc }, "transactions": txns,
        "totals": { "partner_clearing": -by_kind("partner:"), "held_in_escrow": by_kind("escrow:"), "payable_to_providers": by_kind("payable:"),
                    "refunds_due": by_kind("refund:"), "platform_fees": by_kind("platform:"), "gst_payable": by_kind("tax:") },
        "accounts": rows.iter().map(|(c, k, d, cr)| json!({ "code": c, "kind": k, "debit": d, "credit": cr })).collect::<Vec<_>>()
    })))
}

type HmacSha256 = Hmac<Sha256>;

/// Partner webhook: HMAC-SHA256 over the raw body; de-duplicated by event id.
pub async fn webhook(
    State(st): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> AppResult<Json<Value>> {
    let sig = headers
        .get("x-signature")
        .and_then(|v| v.to_str().ok())
        .ok_or(AppError::Unauthorized)?;
    let mut mac = HmacSha256::new_from_slice(st.cfg.webhook_secret.as_bytes())
        .map_err(|e| AppError::Internal(e.to_string()))?;
    mac.update(&body);
    let expected = hex::decode(sig).map_err(|_| AppError::Unauthorized)?;
    mac.verify_slice(&expected)
        .map_err(|_| AppError::Unauthorized)?;
    let v: Value =
        serde_json::from_slice(&body).map_err(|_| AppError::BadRequest("Invalid JSON".into()))?;
    let event_id = v["id"]
        .as_str()
        .ok_or_else(|| AppError::BadRequest("Missing event id".into()))?;
    let inserted = sqlx::query("INSERT INTO webhook_event (event_id, payload) VALUES ($1,$2) ON CONFLICT (event_id) DO NOTHING")
        .bind(event_id)
        .bind(&v)
        .execute(&st.db)
        .await?
        .rows_affected();
    if inserted == 1 {
        sqlx::query("UPDATE webhook_event SET processed_at = now() WHERE event_id = $1")
            .bind(event_id)
            .execute(&st.db)
            .await?;
    }
    Ok(Json(
        json!({ "received": true, "duplicate": inserted == 0 }),
    ))
}
