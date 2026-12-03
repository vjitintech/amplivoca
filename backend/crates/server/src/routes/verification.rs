use axum::{
    extract::{Path, Query, State},
    Json,
};
use domain::verification::{decide, kyb_problems, Decision, KybInput, VError, VStatus};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    audit,
    auth::AuthCtx,
    error::{AppError, AppResult},
    state::AppState,
};

pub const BRAND_KINDS: [&str; 6] = [
    "company",
    "startup",
    "small_business",
    "solo_professional",
    "ngo",
    "agency",
];

fn opt(s: &Option<String>) -> Option<String> {
    s.as_ref()
        .map(|x| x.trim().to_uppercase())
        .filter(|x| !x.is_empty())
}

#[derive(Deserialize)]
pub struct OrgReq {
    pub legal_name: String,
    pub entity_type: String,
    pub cin: Option<String>,
    pub pan: Option<String>,
    pub gstin: Option<String>,
    pub udyam: Option<String>,
    pub dpiit: Option<String>,
    pub brand_kind: Option<String>,
}

pub async fn register_org(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Json(r): Json<OrgReq>,
) -> AppResult<Json<Value>> {
    ctx.require(&["business"])?;
    let (cin, pan, gstin) = (opt(&r.cin), opt(&r.pan), opt(&r.gstin));
    let problems = kyb_problems(&KybInput {
        entity_type: &r.entity_type,
        legal_name: &r.legal_name,
        cin: cin.as_deref(),
        pan: pan.as_deref(),
        gstin: gstin.as_deref(),
    });
    if !problems.is_empty() {
        return Err(AppError::Unprocessable(problems.join(" ")));
    }
    let kind = r.brand_kind.as_deref().unwrap_or("company");
    if !BRAND_KINDS.contains(&kind) {
        return Err(AppError::Unprocessable(
            "Choose what best describes your brand.".into(),
        ));
    }
    let mut tx = st.db.begin().await?;
    let existing: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM organisation WHERE owner_profile = $1")
            .bind(ctx.profile_id)
            .fetch_optional(&mut *tx)
            .await?;
    let org_id = existing.unwrap_or_else(Uuid::now_v7);
    sqlx::query(
        "INSERT INTO organisation (id, owner_profile, legal_name, entity_type, cin, pan, gstin, udyam, dpiit, brand_kind) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
         ON CONFLICT (id) DO UPDATE SET legal_name=$3, entity_type=$4, cin=$5, pan=$6, gstin=$7, udyam=$8, dpiit=$9, brand_kind=$10",
    )
    .bind(org_id)
    .bind(ctx.profile_id)
    .bind(r.legal_name.trim())
    .bind(&r.entity_type)
    .bind(&cin)
    .bind(&pan)
    .bind(&gstin)
    .bind(opt(&r.udyam))
    .bind(opt(&r.dpiit))
    .bind(kind)
    .execute(&mut *tx)
    .await?;
    open_case(&mut tx, ctx.profile_id, "kyb", &ctx.verification).await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "organisation.registered",
        &format!("organisation:{org_id}"),
        json!({ "entity_type": r.entity_type }),
    )
    .await?;
    tx.commit().await?;
    crate::routes::brands::ensure_items(&st.db, org_id).await?;
    my_org(State(st), ctx).await
}

/// Opens (or re-opens) a verification case. Approved profiles keep their status.
async fn open_case(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    profile: Uuid,
    check: &str,
    current: &str,
) -> AppResult<()> {
    let open: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT id, status FROM verification_case WHERE profile_id = $1 AND check_type = $2 ORDER BY created_at DESC LIMIT 1",
    )
    .bind(profile)
    .bind(check)
    .fetch_optional(&mut **tx)
    .await?;
    match (open, current) {
        (_, "approved") => Ok(()),
        (Some((id, s)), _) if s == "pending" => {
            let _ = id;
            Ok(())
        }
        (Some((id, s)), _) => {
            let next = decide(
                VStatus::parse(&s).unwrap_or(VStatus::Pending),
                Decision::Resubmit,
                None,
            )
            .map_err(|e| AppError::Conflict(format!("Cannot resubmit: {e}.")))?;
            sqlx::query("UPDATE verification_case SET status = $2, reason = NULL, decided_at = NULL WHERE id = $1").bind(id).bind(next.as_str()).execute(&mut **tx).await?;
            sqlx::query("UPDATE role_profile SET verification_status = 'pending' WHERE id = $1")
                .bind(profile)
                .execute(&mut **tx)
                .await?;
            Ok(())
        }
        (None, _) => {
            sqlx::query("INSERT INTO verification_case (id, profile_id, check_type, retain_until) VALUES ($1,$2,$3, current_date + 365*3)")
                .bind(Uuid::now_v7())
                .bind(profile)
                .bind(check)
                .execute(&mut **tx)
                .await?;
            Ok(())
        }
    }
}

pub async fn my_org(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    ctx.require(&["business"])?;
    #[allow(clippy::type_complexity)]
    let org: Option<(Uuid, String, String, Option<String>, Option<String>, Option<String>, Option<String>, Option<String>, String, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, legal_name, entity_type, cin, pan, gstin, udyam, dpiit, brand_kind, logo_media FROM organisation WHERE owner_profile = $1",
    )
    .bind(ctx.profile_id)
    .fetch_optional(&st.db)
    .await?;
    let case: Option<(String, Option<String>)> =
        sqlx::query_as("SELECT status, reason FROM verification_case WHERE profile_id = $1 ORDER BY created_at DESC LIMIT 1")
            .bind(ctx.profile_id)
            .fetch_optional(&st.db)
            .await?;
    Ok(Json(json!({
        "organisation": org.map(|(id, n, t, c, p, g, u, d, k, logo)| json!({ "logo_url": crate::routes::media::url(logo), "id": id, "legal_name": n, "entity_type": t, "cin": c, "pan": p, "gstin": g, "udyam": u, "dpiit": d, "brand_kind": k })),
        "verification": case.map(|(s, r)| json!({ "status": s, "reason": r })),
        "brand_profile": brand_profile(&st, ctx.profile_id).await?,
        "profile_status": ctx.verification,
    })))
}

/// Creators and leads ask for review once their profile is complete.
pub async fn request_review(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    ctx.require(&["creator", "lead"])?;
    let table = if ctx.role == "creator" {
        "creator_profile"
    } else {
        "lead_profile"
    };
    let has: Option<Uuid> = sqlx::query_scalar(&format!(
        "SELECT profile_id FROM {table} WHERE profile_id = $1"
    ))
    .bind(ctx.profile_id)
    .fetch_optional(&st.db)
    .await?;
    if has.is_none() {
        return Err(AppError::Conflict(
            "Complete your profile before requesting verification.".into(),
        ));
    }
    let mut tx = st.db.begin().await?;
    open_case(
        &mut tx,
        ctx.profile_id,
        if ctx.role == "creator" {
            "creator_review"
        } else {
            "lead_review"
        },
        &ctx.verification,
    )
    .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "verification.requested",
        &format!("profile:{}", ctx.profile_id),
        json!({ "role": ctx.role }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "requested": true })))
}

#[derive(Deserialize)]
pub struct QueueQ {
    pub status: Option<String>,
}

pub async fn queue(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Query(q): Query<QueueQ>,
) -> AppResult<Json<Value>> {
    ctx.require(&["admin"])?;
    let status = q.status.unwrap_or_else(|| "pending".into());
    let rows: Vec<(Uuid, Uuid, String, String, String, Option<String>, chrono::DateTime<chrono::Utc>, String, Option<String>, Option<String>, Option<String>, Option<String>, i64)> = sqlx::query_as(
        "SELECT vc.id, vc.profile_id, vc.check_type, vc.status, rp.role, vc.reason, vc.created_at, a.display_name,
                o.legal_name, o.entity_type, o.pan, o.cin,
                (SELECT count(*) FROM organisation o2 WHERE o.pan IS NOT NULL AND o2.pan = o.pan AND o2.id <> o.id)
         FROM verification_case vc JOIN role_profile rp ON rp.id = vc.profile_id JOIN account a ON a.id = rp.account_id
         LEFT JOIN organisation o ON o.owner_profile = vc.profile_id
         WHERE vc.status = $1 ORDER BY vc.created_at ASC LIMIT 200",
    )
    .bind(&status)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(
        json!({ "items": rows.into_iter().map(|(id, pid, ct, s, role, reason, at, name, ln, et, pan, cin, dup)| json!({
        "id": id, "profile_id": pid, "check_type": ct, "status": s, "role": role, "reason": reason, "created_at": at, "display_name": name,
        "organisation": ln.map(|l| json!({ "legal_name": l, "entity_type": et, "pan": pan, "cin": cin })),
        "risk_flags": if dup > 0 { vec![format!("PAN also used by {dup} other organisation(s)")] } else { vec![] }
    })).collect::<Vec<_>>() }),
    ))
}

#[derive(Deserialize)]
pub struct DecideReq {
    pub decision: String,
    pub reason: Option<String>,
}

pub async fn decide_case(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Json(r): Json<DecideReq>,
) -> AppResult<Json<Value>> {
    ctx.require(&["admin"])?;
    let d = match r.decision.as_str() {
        "approve" => Decision::Approve,
        "reject" => Decision::Reject,
        "needs_info" => Decision::RequestInfo,
        _ => {
            return Err(AppError::Unprocessable(
                "Decision must be approve, reject or needs_info.".into(),
            ))
        }
    };
    let mut tx = st.db.begin().await?;
    if matches!(d, Decision::Approve) {
        // T23: a brand is approved only after every checklist item has been reviewed.
        let open_items: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM verification_case vc JOIN organisation o ON o.owner_profile = vc.profile_id
               JOIN verification_item i ON i.org_id = o.id
              WHERE vc.id = $1 AND vc.check_type = 'kyb' AND i.status = 'pending'",
        )
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
        if open_items > 0 {
            return Err(AppError::Unprocessable(format!(
                "Review every checklist item before approving ({open_items} still pending)."
            )));
        }
    }
    let (pid, status): (Uuid, String) =
        sqlx::query_as("SELECT profile_id, status FROM verification_case WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
    let next = decide(
        VStatus::parse(&status).unwrap_or(VStatus::Pending),
        d,
        r.reason.as_deref(),
    )
    .map_err(|e| match e {
        VError::ReasonRequired => AppError::Unprocessable(
            "Give a reason (at least 5 characters) for this decision.".into(),
        ),
        other => AppError::Conflict(format!("This case is already {status}. ({other})")),
    })?;
    sqlx::query("UPDATE verification_case SET status = $2, reason = $3, reviewer_id = $4, decided_at = now() WHERE id = $1")
        .bind(id)
        .bind(next.as_str())
        .bind(r.reason.as_deref().map(str::trim))
        .bind(ctx.account_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE role_profile SET verification_status = $2 WHERE id = $1")
        .bind(pid)
        .bind(next.as_str())
        .execute(&mut *tx)
        .await?;
    if next.as_str() == "approved" {
        crate::routes::brands::on_approved(&mut tx, pid).await?;
    }
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "verification.decided",
        &format!("case:{id}"),
        json!({ "decision": r.decision, "to": next.as_str(), "reason": r.reason }),
    )
    .await?;
    tx.commit().await?;
    let (title, body) = match next.as_str() {
        "approved" => (
            "You're verified on Amplivoca",
            "Your profile now shows the verified badge.".to_string(),
        ),
        "needs_info" => (
            "We need a little more information",
            r.reason.clone().unwrap_or_default(),
        ),
        "rejected" => (
            "Your verification was not approved",
            r.reason.clone().unwrap_or_default(),
        ),
        _ => ("Your verification status changed", String::new()),
    };
    crate::routes::notifications::send(
        &st,
        pid,
        "verification",
        title,
        &body,
        Some("/dashboard".into()),
    )
    .await;
    Ok(Json(json!({ "id": id, "status": next.as_str() })))
}

#[derive(Deserialize)]
pub struct SuspendReq {
    pub reason: String,
    #[serde(default)]
    pub reinstate: bool,
}

pub async fn suspend_profile(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(pid): Path<Uuid>,
    Json(r): Json<SuspendReq>,
) -> AppResult<Json<Value>> {
    ctx.require(&["admin"])?;
    let mut tx = st.db.begin().await?;
    let status: String =
        sqlx::query_scalar("SELECT verification_status FROM role_profile WHERE id = $1 FOR UPDATE")
            .bind(pid)
            .fetch_one(&mut *tx)
            .await?;
    let d = if r.reinstate {
        Decision::Reinstate
    } else {
        Decision::Suspend
    };
    let next = decide(
        VStatus::parse(&status).unwrap_or(VStatus::Pending),
        d,
        Some(&r.reason),
    )
    .map_err(|e| AppError::Conflict(e.to_string()))?;
    sqlx::query("UPDATE role_profile SET verification_status = $2 WHERE id = $1")
        .bind(pid)
        .bind(next.as_str())
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        if r.reinstate {
            "profile.reinstated"
        } else {
            "profile.suspended"
        },
        &format!("profile:{pid}"),
        json!({ "reason": r.reason }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        json!({ "profile_id": pid, "verification_status": next.as_str() }),
    ))
}

pub async fn verify_audit(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    ctx.require(&["admin"])?;
    let rows: Vec<(i64, String, String, Value, String, String, chrono::DateTime<chrono::Utc>)> =
        sqlx::query_as("SELECT id, action, subject, detail, prev_hash, hash, created_at FROM audit_event ORDER BY id").fetch_all(&st.db).await?;
    let mut prev = audit::GENESIS.to_string();
    for (id, action, subject, detail, prev_hash, hash, at) in &rows {
        let expect = audit::link_hash(&prev, action, subject, detail, &at.to_rfc3339());
        if prev_hash != &prev || hash != &expect {
            return Ok(Json(
                json!({ "valid": false, "broken_at": id, "events": rows.len() }),
            ));
        }
        prev = hash.clone();
    }
    Ok(Json(
        json!({ "valid": true, "events": rows.len(), "head": prev }),
    ))
}

async fn brand_profile(st: &AppState, profile: Uuid) -> AppResult<Value> {
    #[allow(clippy::type_complexity)]
    let r: Option<(String, Option<String>, Option<String>, Option<i32>, Option<String>, Option<chrono::DateTime<chrono::Utc>>, Option<chrono::NaiveDate>)> = sqlx::query_as(
        "SELECT about, website, city, founded_year, contact_email, verified_at, next_check_on FROM organisation WHERE owner_profile = $1",
    )
    .bind(profile)
    .fetch_optional(&st.db)
    .await?;
    Ok(r.map(|(a, w, c, f, e, v, n)| json!({ "about": a, "website": w, "city": c, "founded_year": f, "contact_email": e, "verified_at": v,
        "next_check_on": n, "recheck": domain::brand_checks::recheck_state(n, chrono::Utc::now().date_naive()) })).unwrap_or(Value::Null))
}
