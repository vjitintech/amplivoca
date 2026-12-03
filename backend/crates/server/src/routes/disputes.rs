//! Disputes, admin decisions and the review-window auto-approval job.
use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    audit,
    auth::AuthCtx,
    error::{AppError, AppResult},
    routes::{
        deal_room::{deal_view, ensure_party, load_deal},
        payments::{lock_milestone, set_deal_status, settle_milestone},
    },
    state::AppState,
};

pub const RULES: &[(&str, &str)] = &[
    (
        "deliverable_missing",
        "An agreed deliverable was not delivered",
    ),
    (
        "quality_below_spec",
        "Delivered work does not meet the agreed acceptance checklist",
    ),
    ("late_delivery", "Delivered after the agreed due date"),
    (
        "disclosure_missing",
        "Required sponsorship disclosure is missing",
    ),
    (
        "evidence_invalid",
        "Evidence is missing, unverifiable or duplicated",
    ),
];

#[derive(Deserialize)]
pub struct DisputeReq {
    pub rule_ref: String,
    pub reason: String,
}

pub async fn rules() -> Json<Value> {
    Json(
        json!({ "rules": RULES.iter().map(|(k, v)| json!({ "key": k, "label": v })).collect::<Vec<_>>() }),
    )
}

pub async fn open_dispute(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(mid): Path<Uuid>,
    Json(r): Json<DisputeReq>,
) -> AppResult<Json<Value>> {
    if !RULES.iter().any(|(k, _)| *k == r.rule_ref) {
        return Err(AppError::Unprocessable(
            "Choose which agreed rule was not met.".into(),
        ));
    }
    if r.reason.trim().len() < 20 {
        return Err(AppError::Unprocessable(
            "Explain the problem with specific evidence (at least 20 characters).".into(),
        ));
    }
    let mut tx = st.db.begin().await?;
    let m = lock_milestone(&mut tx, mid).await?;
    let d = load_deal(&mut *tx, m.deal_id, true).await?;
    ensure_party(&d, ctx.profile_id)?;
    if d.owner != ctx.profile_id {
        return Err(AppError::Forbidden(
            "Only the paying party can dispute a submission.".into(),
        ));
    }
    let next = domain::deal::milestone_next(&m.status, "dispute")?;
    if m.deadline
        .map(|dl| dl < chrono::Utc::now())
        .unwrap_or(false)
    {
        return Err(AppError::Conflict(
            "The review window has closed for this milestone.".into(),
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO dispute (id, milestone_id, raised_by, rule_ref, reason) VALUES ($1,$2,$3,$4,$5)")
        .bind(id)
        .bind(mid)
        .bind(ctx.profile_id)
        .bind(&r.rule_ref)
        .bind(r.reason.trim())
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE milestone SET status = $2 WHERE id = $1")
        .bind(mid)
        .bind(next)
        .execute(&mut *tx)
        .await?;
    set_deal_status(&mut tx, &st, m.deal_id, &d.status, "dispute_opened").await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "dispute.opened",
        &format!("dispute:{id}"),
        json!({ "milestone": mid, "rule": r.rule_ref }),
    )
    .await?;
    tx.commit().await?;
    crate::routes::notifications::milestone(&st, mid, false, "dispute", "{other} raised a dispute", "An Amplivoca reviewer will decide using the agreed checklist. Add any evidence in the Deal Room.").await;
    st.hub.publish(
        m.deal_id,
        "milestone.status_changed",
        json!({ "milestone_id": mid, "from": m.status, "to": next }),
    );
    deal_view(&st, m.deal_id, ctx.profile_id).await.map(Json)
}

#[derive(Deserialize)]
pub struct ListQ {
    pub status: Option<String>,
}

pub async fn admin_list(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Query(q): Query<ListQ>,
) -> AppResult<Json<Value>> {
    ctx.require(&["admin"])?;
    let rows: Vec<(Uuid, Uuid, String, String, String, Option<String>, Option<i32>, chrono::DateTime<chrono::Utc>, Uuid, String, i64, String)> = sqlx::query_as(
        "SELECT x.id, x.milestone_id, x.rule_ref, x.reason, x.status, x.outcome, x.release_bps, x.created_at, m.deal_id, m.title, m.amount, m.acceptance
         FROM dispute x JOIN milestone m ON m.id = x.milestone_id WHERE x.status = $1 ORDER BY x.created_at",
    )
    .bind(q.status.unwrap_or_else(|| "open".into()))
    .fetch_all(&st.db)
    .await?;
    let mut items = vec![];
    for (id, mid, rule, reason, status, outcome, bps, at, deal_id, title, amount, acceptance) in
        rows
    {
        let d = load_deal(&st.db, deal_id, false).await?;
        let view = deal_view(&st, deal_id, d.owner).await?;
        let evidence: Vec<(String, Option<String>)> = sqlx::query_as("SELECT description, url FROM evidence_item WHERE milestone_id = $1 ORDER BY created_at").bind(mid).fetch_all(&st.db).await?;
        items.push(json!({ "id": id, "milestone_id": mid, "rule_ref": rule, "rule": RULES.iter().find(|(k, _)| *k == rule).map(|(_, v)| *v), "reason": reason,
            "status": status, "outcome": outcome, "release_bps": bps, "created_at": at, "deal_id": deal_id, "deal_title": view["title"], "owner": view["owner"]["name"],
            "provider": view["provider"]["name"], "milestone": { "title": title, "amount": amount, "acceptance": acceptance },
            "evidence": evidence.into_iter().map(|(d, u)| json!({ "description": d, "url": u })).collect::<Vec<_>>() }));
    }
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
pub struct DecideReq {
    pub outcome: String,
    pub release_bps: Option<i64>,
    pub note: String,
}

pub async fn admin_decide(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Json(r): Json<DecideReq>,
) -> AppResult<Json<Value>> {
    ctx.require(&["admin"])?;
    if r.note.trim().len() < 10 {
        return Err(AppError::Unprocessable(
            "Record the reasoning for this decision (at least 10 characters).".into(),
        ));
    }
    let (share, event): (Option<i64>, &'static str) = match r.outcome.as_str() {
        "release" => (Some(10_000), "decide_release"),
        "refund" => (Some(0), "decide_refund"),
        "partial" => match r.release_bps {
            Some(b) if (1..=9_999).contains(&b) => (Some(b), "decide_partial"),
            _ => {
                return Err(AppError::Unprocessable(
                    "A partial outcome needs a release share between 0.01% and 99.99%.".into(),
                ))
            }
        },
        "rework" => (None, "decide_rework"),
        _ => {
            return Err(AppError::Unprocessable(
                "Outcome must be release, partial, refund or rework.".into(),
            ))
        }
    };
    let mut tx = st.db.begin().await?;
    let (mid, status): (Uuid, String) =
        sqlx::query_as("SELECT milestone_id, status FROM dispute WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
    if status != "open" && status != "under_review" {
        return Err(AppError::Conflict(format!(
            "This dispute is already {status}."
        )));
    }
    match share {
        Some(bps) => {
            settle_milestone(&mut tx, &st, mid, bps, event, &format!("dispute-{id}")).await?
        }
        None => {
            // Rework: back to funded; the provider resubmits evidence. Funds stay held.
            let m = lock_milestone(&mut tx, mid).await?;
            let next = domain::deal::milestone_next(&m.status, event)?;
            sqlx::query("UPDATE milestone SET status = $2, review_deadline = NULL WHERE id = $1")
                .bind(mid)
                .bind(next)
                .execute(&mut *tx)
                .await?;
            let d = load_deal(&mut *tx, m.deal_id, true).await?;
            let still: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM milestone WHERE deal_id = $1 AND status = 'disputed'",
            )
            .bind(m.deal_id)
            .fetch_one(&mut *tx)
            .await?;
            if still == 0 && d.status == "disputed" {
                set_deal_status(&mut tx, &st, m.deal_id, &d.status, "dispute_closed").await?;
            }
            st.hub.publish(
                m.deal_id,
                "milestone.status_changed",
                json!({ "milestone_id": mid, "from": m.status, "to": next }),
            );
        }
    }
    sqlx::query("UPDATE dispute SET status = 'resolved', outcome = $2, release_bps = $3, decided_by = $4, decided_at = now() WHERE id = $1")
        .bind(id)
        .bind(&r.outcome)
        .bind(share.map(|s| s as i32))
        .bind(ctx.account_id)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "dispute.decided",
        &format!("dispute:{id}"),
        json!({ "outcome": r.outcome, "release_bps": share, "note": r.note }),
    )
    .await?;
    tx.commit().await?;
    for to_owner in [true, false] {
        crate::routes::notifications::milestone(
            &st,
            mid,
            to_owner,
            "dispute",
            &format!("Dispute decided: {}", r.outcome),
            r.note.trim(),
        )
        .await;
    }
    Ok(Json(
        json!({ "id": id, "status": "resolved", "outcome": r.outcome, "release_bps": share }),
    ))
}

/// Auto-approves submitted milestones whose review window has passed with no dispute. Never leaves funds on indefinite hold.
pub async fn run_review_expiry(st: &AppState) -> AppResult<usize> {
    let due: Vec<(Uuid,)> = sqlx::query_as("SELECT id FROM milestone WHERE status = 'submitted' AND review_deadline < now() ORDER BY review_deadline LIMIT 200").fetch_all(&st.db).await?;
    let mut n = 0;
    for (mid,) in due {
        let mut tx = st.db.begin().await?;
        let m = lock_milestone(&mut tx, mid).await?;
        if m.status != "submitted" {
            continue;
        }
        settle_milestone(&mut tx, st, mid, 10_000, "window_expired", "auto").await?;
        audit::record(
            &mut tx,
            None,
            "milestone.auto_released",
            &format!("milestone:{mid}"),
            json!({ "reason": "review window expired" }),
        )
        .await?;
        tx.commit().await?;
        crate::routes::notifications::milestone(
            st,
            mid,
            false,
            "payment",
            "Payment released automatically",
            "The review window ended with no dispute, so the payment was released to you.",
        )
        .await;
        n += 1;
    }
    Ok(n)
}

pub async fn trigger_review_expiry(
    State(st): State<AppState>,
    ctx: AuthCtx,
) -> AppResult<Json<Value>> {
    ctx.require(&["admin"])?;
    Ok(Json(json!({ "released": run_review_expiry(&st).await? })))
}

pub fn spawn_jobs(st: AppState) {
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(std::time::Duration::from_secs(60));
        loop {
            tick.tick().await;
            match run_review_expiry(&st).await {
                Ok(n) if n > 0 => tracing::info!(released = n, "review-window job"),
                Err(e) => tracing::warn!(error = %e, "review-window job failed"),
                _ => {}
            }
        }
    });
}
