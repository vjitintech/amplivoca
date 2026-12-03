//! Division B: campaigns, lead applications and selection, participants, incentives and reports.
use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::NaiveDate;
use domain::campaign::{campaign_next, rank_lead, LeadSpec};
use serde::Deserialize;
use serde_json::{json, Value};
use shared_kernel::{campaign_budget, Money};
use uuid::Uuid;

use crate::{
    audit,
    auth::AuthCtx,
    error::{AppError, AppResult},
    state::AppState,
};

const KINDS: &[&str] = &[
    "app_testing",
    "product_trial",
    "research",
    "sampling",
    "activation",
    "mystery_shopping",
];

#[derive(Deserialize)]
pub struct CampaignReq {
    pub title: String,
    pub objective: String,
    pub kind: String,
    pub cities: Vec<String>,
    pub task_spec: String,
    pub evidence_spec: String,
    pub completion_rule: String,
    pub target_participants: i32,
    pub incentive_per_participant: i64,
    pub lead_fee: i64,
    pub platform_fee_bps: Option<i32>,
    pub lead_type_required: Option<String>,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    /// T33: optional structured study, e.g. {"type":"brand_lift","brand":"...","exposure_url":"https://..."}.
    pub study: Option<Value>,
    /// T34: "receipt" or "photo" when each participant must show proof of use.
    pub proof_required: Option<String>,
}

#[derive(Deserialize)]
pub struct BudgetQ {
    pub lead_fee: i64,
    pub incentive: i64,
    pub participants: i64,
    pub fee_bps: Option<i64>,
}

pub async fn budget_preview(Query(q): Query<BudgetQ>) -> AppResult<Json<Value>> {
    let b = campaign_budget(
        Money(q.lead_fee),
        Money(q.incentive),
        q.participants,
        q.fee_bps.unwrap_or(1000),
    )?;
    Ok(Json(json!(b)))
}

pub async fn create_campaign(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Json(r): Json<CampaignReq>,
) -> AppResult<Json<Value>> {
    ctx.require(&["business"])?;
    ctx.require_approved()?;
    crate::routes::brands::require_current(&st, ctx.profile_id).await?;
    let mut p: Vec<&str> = vec![];
    if r.title.trim().len() < 5 {
        p.push("Title must be at least 5 characters.");
    }
    if r.objective.trim().len() < 20 {
        p.push("Describe the objective in at least 20 characters.");
    }
    if !KINDS.contains(&r.kind.as_str()) {
        p.push("Choose a campaign type.");
    }
    if r.cities.iter().all(|c| c.trim().is_empty()) {
        p.push("Add at least one city (or 'online').");
    }
    if r.task_spec.trim().len() < 20 {
        p.push("Describe the participant task in at least 20 characters.");
    }
    if r.evidence_spec.trim().len() < 10 {
        p.push("Say what evidence proves completion.");
    }
    if r.completion_rule.trim().len() < 10 {
        p.push("Define what counts as a completed participant.");
    }
    if r.target_participants <= 0 || r.target_participants > 100_000 {
        p.push("Target participants must be between 1 and 100,000.");
    }
    if r.incentive_per_participant < 0 || r.lead_fee <= 0 {
        p.push("Lead fee must be positive and incentives cannot be negative.");
    }
    if r.ends_on < r.starts_on || r.starts_on < chrono::Utc::now().date_naive() {
        p.push("Dates are invalid: start today or later, and end on or after the start.");
    }
    if let Some(t) = &r.lead_type_required {
        if !["individual", "group", "agency"].contains(&t.as_str()) {
            p.push("Lead type must be individual, group or agency.");
        }
    }
    let fee = r.platform_fee_bps.unwrap_or(1000);
    if !(0..=3000).contains(&fee) {
        p.push("Platform fee must be between 0% and 30%.");
    }
    if let Some(k) = r.proof_required.as_deref().filter(|k| !k.is_empty()) {
        if !crate::routes::proof::KINDS.contains(&k) {
            p.push("Proof of use must be a receipt or a photo.");
        }
    }
    if let Some(s) = &r.study {
        if let Err(e) = domain::study::parse(s) {
            return Err(AppError::Unprocessable(e));
        }
    }
    if !p.is_empty() {
        return Err(AppError::Unprocessable(p.join(" ")));
    }
    let cities: Vec<String> = {
        let mut v: Vec<String> = r
            .cities
            .iter()
            .map(|c| c.trim().to_lowercase())
            .filter(|c| !c.is_empty())
            .collect();
        v.sort();
        v.dedup();
        v
    };
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO campaign (id, owner_profile, title, objective, kind, cities, task_spec, evidence_spec, completion_rule, target_participants,
            incentive_per_participant, lead_fee, platform_fee_bps, lead_type_required, starts_on, ends_on)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16)",
    )
    .bind(id)
    .bind(ctx.profile_id)
    .bind(r.title.trim())
    .bind(r.objective.trim())
    .bind(&r.kind)
    .bind(&cities)
    .bind(r.task_spec.trim())
    .bind(r.evidence_spec.trim())
    .bind(r.completion_rule.trim())
    .bind(r.target_participants)
    .bind(r.incentive_per_participant)
    .bind(r.lead_fee)
    .bind(fee)
    .bind(&r.lead_type_required)
    .bind(r.starts_on)
    .bind(r.ends_on)
    .execute(&st.db)
    .await?;
    if let Some(s) = &r.study {
        crate::routes::studies::attach(&st, id, s).await?;
    }
    if let Some(k) = r.proof_required.as_deref().filter(|k| !k.is_empty()) {
        crate::routes::proof::set_required(&st, id, k).await?;
    }
    campaign_json(&st, id).await.map(Json)
}

#[derive(sqlx::FromRow)]
pub struct CampaignRow {
    pub id: Uuid,
    pub owner_profile: Uuid,
    pub title: String,
    pub objective: String,
    pub kind: String,
    pub cities: Vec<String>,
    pub task_spec: String,
    pub evidence_spec: String,
    pub completion_rule: String,
    pub target_participants: i32,
    pub incentive_per_participant: i64,
    pub lead_fee: i64,
    pub platform_fee_bps: i32,
    pub lead_type_required: Option<String>,
    pub starts_on: NaiveDate,
    pub ends_on: NaiveDate,
    pub status: String,
    pub lead_profile: Option<Uuid>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}
const COLS: &str = "id, owner_profile, title, objective, kind, cities, task_spec, evidence_spec, completion_rule, target_participants, incentive_per_participant,
    lead_fee, platform_fee_bps, lead_type_required, starts_on, ends_on, status, lead_profile, created_at";

pub async fn load_campaign<'e, E: sqlx::PgExecutor<'e>>(ex: E, id: Uuid) -> AppResult<CampaignRow> {
    Ok(
        sqlx::query_as(&format!("SELECT {COLS} FROM campaign WHERE id = $1"))
            .bind(id)
            .fetch_one(ex)
            .await?,
    )
}

pub fn campaign_value(c: &CampaignRow) -> Value {
    let budget = campaign_budget(
        Money(c.lead_fee),
        Money(c.incentive_per_participant),
        c.target_participants as i64,
        c.platform_fee_bps as i64,
    )
    .ok();
    json!({ "id": c.id, "owner_profile": c.owner_profile, "title": c.title, "objective": c.objective, "kind": c.kind, "cities": c.cities, "task_spec": c.task_spec, "evidence_spec": c.evidence_spec,
        "completion_rule": c.completion_rule, "target_participants": c.target_participants, "incentive_per_participant": c.incentive_per_participant, "lead_fee": c.lead_fee, "platform_fee_bps": c.platform_fee_bps,
        "lead_type_required": c.lead_type_required, "starts_on": c.starts_on, "ends_on": c.ends_on, "status": c.status, "lead_profile": c.lead_profile, "created_at": c.created_at, "budget": budget })
}

pub async fn campaign_json(st: &AppState, id: Uuid) -> AppResult<Value> {
    let c = load_campaign(&st.db, id).await?;
    let mut v = campaign_value(&c);
    let (owner, org): (String, Option<String>) = sqlx::query_as(
        "SELECT a.display_name, o.legal_name FROM role_profile rp JOIN account a ON a.id = rp.account_id LEFT JOIN organisation o ON o.owner_profile = rp.id WHERE rp.id = $1",
    )
    .bind(c.owner_profile)
    .fetch_one(&st.db)
    .await?;
    v["owner_name"] = json!(org.unwrap_or(owner));
    let deal: Option<(Uuid, String)> =
        sqlx::query_as("SELECT id, status FROM deal WHERE division = 'b' AND source_id = $1")
            .bind(id)
            .fetch_optional(&st.db)
            .await?;
    v["deal"] = json!(deal.map(|(d, s)| json!({ "id": d, "status": s })));
    let counts: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT count(*), count(*) FILTER (WHERE status IN ('submitted','verified','paid','flagged')), count(*) FILTER (WHERE status IN ('verified','paid')), count(*) FILTER (WHERE status = 'flagged')
         FROM participation WHERE campaign_id = $1",
    )
    .bind(id)
    .fetch_one(&st.db)
    .await?;
    v["participants"] = json!({ "enrolled": counts.0, "submitted": counts.1, "verified": counts.2, "flagged": counts.3 });
    Ok(v)
}

pub async fn list_campaigns(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    let rows: Vec<CampaignRow> = match ctx.role.as_str() {
        "business" => sqlx::query_as(&format!("SELECT {COLS} FROM campaign WHERE owner_profile = $1 ORDER BY created_at DESC")).bind(ctx.profile_id).fetch_all(&st.db).await?,
        "lead" => {
            sqlx::query_as(&format!("SELECT {COLS} FROM campaign WHERE status = 'published' OR lead_profile = $1 ORDER BY created_at DESC LIMIT 100"))
                .bind(ctx.profile_id)
                .fetch_all(&st.db)
                .await?
        }
        _ => sqlx::query_as(&format!("SELECT {COLS} FROM campaign WHERE status IN ('recruiting','live') ORDER BY created_at DESC LIMIT 100")).fetch_all(&st.db).await?,
    };
    let mut items = vec![];
    for c in &rows {
        let mut v = campaign_value(c);
        if ctx.role == "lead" {
            let applied: Option<String> = sqlx::query_scalar(
                "SELECT status FROM lead_application WHERE campaign_id = $1 AND lead_profile = $2",
            )
            .bind(c.id)
            .bind(ctx.profile_id)
            .fetch_optional(&st.db)
            .await?;
            v["my_application"] = json!(applied);
        }
        items.push(v);
    }
    Ok(Json(json!({ "items": items })))
}

pub async fn get_campaign(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let c = load_campaign(&st.db, id).await?;
    let visible = c.owner_profile == ctx.profile_id
        || c.lead_profile == Some(ctx.profile_id)
        || ctx.role == "admin"
        || (c.status != "draft" && c.status != "cancelled");
    if !visible {
        return Err(AppError::NotFound);
    }
    let mut v = campaign_json(&st, id).await?;
    if ctx.role == "lead" {
        let applied: Option<String> = sqlx::query_scalar(
            "SELECT status FROM lead_application WHERE campaign_id = $1 AND lead_profile = $2",
        )
        .bind(id)
        .bind(ctx.profile_id)
        .fetch_optional(&st.db)
        .await?;
        v["my_application"] = json!(applied);
    }
    Ok(Json(v))
}

fn owner_of(c: &CampaignRow, ctx: &AuthCtx) -> AppResult<()> {
    if c.owner_profile == ctx.profile_id {
        Ok(())
    } else {
        Err(AppError::NotFound)
    }
}

pub async fn publish(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let c = load_campaign(&st.db, id).await?;
    owner_of(&c, &ctx)?;
    let next = campaign_next(&c.status, "publish")?;
    sqlx::query("UPDATE campaign SET status = $2 WHERE id = $1")
        .bind(id)
        .bind(next)
        .execute(&st.db)
        .await?;
    campaign_json(&st, id).await.map(Json)
}

#[derive(Deserialize)]
pub struct ApplyReq {
    pub plan: String,
    pub proposed_fee: i64,
}

pub async fn apply(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Json(r): Json<ApplyReq>,
) -> AppResult<Json<Value>> {
    ctx.require(&["lead"])?;
    let c = load_campaign(&st.db, id).await?;
    if c.status != "published" {
        return Err(AppError::Conflict(
            "This campaign is not accepting lead applications.".into(),
        ));
    }
    let lead: Option<(String,)> =
        sqlx::query_as("SELECT lead_type FROM lead_profile WHERE profile_id = $1")
            .bind(ctx.profile_id)
            .fetch_optional(&st.db)
            .await?;
    let (lt,) = lead
        .ok_or_else(|| AppError::Conflict("Complete your lead profile before applying.".into()))?;
    if let Some(req) = &c.lead_type_required {
        if req != &lt {
            return Err(AppError::Forbidden(format!(
                "This campaign needs a {req} lead."
            )));
        }
    }
    if r.plan.trim().len() < 30 {
        return Err(AppError::Unprocessable(
            "Describe your recruitment and execution plan (at least 30 characters).".into(),
        ));
    }
    if r.proposed_fee <= 0 {
        return Err(AppError::Unprocessable(
            "Proposed fee must be positive.".into(),
        ));
    }
    let aid = Uuid::now_v7();
    sqlx::query("INSERT INTO lead_application (id, campaign_id, lead_profile, plan, proposed_fee) VALUES ($1,$2,$3,$4,$5)")
        .bind(aid)
        .bind(id)
        .bind(ctx.profile_id)
        .bind(r.plan.trim())
        .bind(r.proposed_fee)
        .execute(&st.db)
        .await
        .map_err(|e| match AppError::from(e) {
            AppError::Conflict(_) => AppError::Conflict("You have already applied to this campaign.".into()),
            o => o,
        })?;
    crate::routes::notifications::send(
        &st,
        c.owner_profile,
        "campaign",
        &format!("New lead application for “{}”", c.title),
        "Compare applications and pick a lead.",
        Some(format!("/campaigns/{id}")),
    )
    .await;
    Ok(Json(json!({ "id": aid, "status": "applied" })))
}

pub async fn applications(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let c = load_campaign(&st.db, id).await?;
    owner_of(&c, &ctx)?;
    let rows: Vec<(Uuid, Uuid, String, i64, String, chrono::DateTime<chrono::Utc>, String, String, Vec<String>, i32, i32, String, String)> = sqlx::query_as(
        "SELECT la.id, la.lead_profile, la.plan, la.proposed_fee, la.status, la.created_at, a.display_name, lp.lead_type, lp.coverage, lp.capacity,
                lp.completed_campaigns, lp.experience, rp.verification_status
         FROM lead_application la JOIN lead_profile lp ON lp.profile_id = la.lead_profile JOIN role_profile rp ON rp.id = la.lead_profile
         JOIN account a ON a.id = rp.account_id WHERE la.campaign_id = $1",
    )
    .bind(id)
    .fetch_all(&st.db)
    .await?;
    let mut items: Vec<(u8, Value)> = rows
        .into_iter()
        .map(|(aid, pid, plan, fee, status, at, name, lt, cov, cap, done, exp, vs)| {
            let (score, why) = rank_lead(&c.cities, c.target_participants, c.lead_type_required.as_deref(), &LeadSpec { lead_type: &lt, coverage: &cov, capacity: cap, completed: done });
            (score, json!({ "id": aid, "lead_profile": pid, "plan": plan, "proposed_fee": fee, "status": status, "created_at": at, "name": name, "lead_type": lt,
                "coverage": cov, "capacity": cap, "completed_campaigns": done, "experience": exp, "verification_status": vs, "score": score, "reasons": why }))
        })
        .collect();
    items.sort_by_key(|x| std::cmp::Reverse(x.0));
    Ok(Json(
        json!({ "items": items.into_iter().map(|(_, v)| v).collect::<Vec<_>>() }),
    ))
}

/// Selecting a lead opens a Division B Deal Room with the lead's proposal as the opening offer.
pub async fn select_lead(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(aid): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let mut tx = st.db.begin().await?;
    let (cid, lead, plan, fee, status): (Uuid, Uuid, String, i64, String) =
        sqlx::query_as("SELECT campaign_id, lead_profile, plan, proposed_fee, status FROM lead_application WHERE id = $1 FOR UPDATE").bind(aid).fetch_one(&mut *tx).await?;
    let c = load_campaign(&mut *tx, cid).await?;
    owner_of(&c, &ctx)?;
    if status != "applied" && status != "shortlisted" {
        return Err(AppError::Conflict(format!(
            "This application is already {status}."
        )));
    }
    let next = campaign_next(&c.status, "select_lead")?;
    sqlx::query("UPDATE lead_application SET status = CASE WHEN id = $1 THEN 'selected' ELSE 'rejected' END WHERE campaign_id = $2 AND status IN ('applied','shortlisted')")
        .bind(aid)
        .bind(cid)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE campaign SET status = $2, lead_profile = $3 WHERE id = $1")
        .bind(cid)
        .bind(next)
        .bind(lead)
        .execute(&mut *tx)
        .await?;
    let deal = Uuid::now_v7();
    sqlx::query("INSERT INTO deal (id, division, source_id, owner_profile, provider_profile) VALUES ($1,'b',$2,$3,$4)")
        .bind(deal)
        .bind(cid)
        .bind(c.owner_profile)
        .bind(lead)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO offer (id, deal_id, from_profile, amount, scope, due_on) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(Uuid::now_v7())
        .bind(deal)
        .bind(lead)
        .bind(fee)
        .bind(format!("Lead compensation: {}", plan.chars().take(200).collect::<String>()))
        .bind(c.ends_on)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "campaign.lead_selected",
        &format!("campaign:{cid}"),
        json!({ "lead": lead, "application": aid }),
    )
    .await?;
    tx.commit().await?;
    crate::routes::notifications::send(
        &st,
        lead,
        "campaign",
        &format!("You were selected to run “{}”", c.title),
        "Agree the terms in the Deal Room to start recruiting.",
        Some(format!("/deals/{deal}")),
    )
    .await;
    Ok(Json(
        json!({ "campaign_id": cid, "status": next, "deal_id": deal }),
    ))
}

// ---------------- T13: participants, fraud controls, incentives ----------------

use crate::auth::sha256_hex;
use crate::routes::payments::post as post_ledger;
use domain::campaign::participation_next;
use domain::ledger::Line;

fn per_participant(c: &CampaignRow) -> (i64, i64, i64) {
    let fee = c.incentive_per_participant * c.platform_fee_bps as i64 / 10_000;
    let gst = fee * shared_kernel::GST_BPS / 10_000;
    (c.incentive_per_participant, fee, gst)
}

fn line(a: &str, d: i64, c: i64) -> Line {
    Line {
        account: a.to_string(),
        debit: d,
        credit: c,
    }
}

/// Owner funds the participant-incentive pool (incentives + fee + GST per participant) once the lead's terms are agreed.
pub async fn fund_incentives(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    body: axum::body::Bytes,
) -> AppResult<Json<Value>> {
    let from_wallet = crate::routes::wallet::wants_wallet(&body)?;
    let mut tx = st.db.begin().await?;
    let c: CampaignRow = sqlx::query_as(&format!(
        "SELECT {COLS} FROM campaign WHERE id = $1 FOR UPDATE"
    ))
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    owner_of(&c, &ctx)?;
    let deal: Option<String> =
        sqlx::query_scalar("SELECT status FROM deal WHERE division = 'b' AND source_id = $1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    if matches!(deal.as_deref(), None | Some("negotiating")) {
        return Err(AppError::Conflict(
            "Agree the lead's terms in the Deal Room before funding incentives.".into(),
        ));
    }
    let next = campaign_next(&c.status, "fund_incentives")?;
    let (inc, fee, gst) = per_participant(&c);
    let total = (inc + fee + gst) * c.target_participants as i64;
    let escrow = format!("escrow:campaign:{id}");
    let source =
        crate::routes::wallet::funding_account(&mut tx, c.owner_profile, total, from_wallet)
            .await?;
    post_ledger(
        &mut tx,
        "fund",
        &format!("campaign:{id}"),
        &format!("fund-pool:{id}"),
        &[line(&source, total, 0), line(&escrow, 0, total)],
    )
    .await?;
    sqlx::query("UPDATE campaign SET status = $2 WHERE id = $1")
        .bind(id)
        .bind(next)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "campaign.pool_funded",
        &format!("campaign:{id}"),
        json!({ "total": total }),
    )
    .await?;
    tx.commit().await?;
    campaign_json(&st, id).await.map(Json)
}

pub async fn my_tasks(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    ctx.require(&["participant"])?;
    let city: Option<String> =
        sqlx::query_scalar("SELECT city FROM participant_profile WHERE profile_id = $1")
            .bind(ctx.profile_id)
            .fetch_optional(&st.db)
            .await?
            .flatten();
    let rows: Vec<CampaignRow> = sqlx::query_as(&format!(
        "SELECT {COLS} FROM campaign c WHERE (status IN ('recruiting','live') AND ($1::text IS NULL OR $1 = ANY(cities) OR 'online' = ANY(cities)))
            OR EXISTS (SELECT 1 FROM participation p WHERE p.campaign_id = c.id AND p.participant_profile = $2)
         ORDER BY created_at DESC LIMIT 50"
    ))
    .bind(&city)
    .bind(ctx.profile_id)
    .fetch_all(&st.db)
    .await?;
    let mut items = vec![];
    for c in &rows {
        let mine: Option<(Uuid, String, bool)> = sqlx::query_as("SELECT id, status, proof_media IS NOT NULL FROM participation WHERE campaign_id = $1 AND participant_profile = $2").bind(c.id).bind(ctx.profile_id).fetch_optional(&st.db).await?;
        let taken: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM participation WHERE campaign_id = $1 AND status NOT IN ('rejected','withdrawn')",
        )
        .bind(c.id)
        .fetch_one(&st.db)
        .await?;
        let (owner, org): (String, Option<String>) = sqlx::query_as(
            "SELECT a.display_name, o.legal_name FROM role_profile rp JOIN account a ON a.id = rp.account_id LEFT JOIN organisation o ON o.owner_profile = rp.id WHERE rp.id = $1",
        )
        .bind(c.owner_profile)
        .fetch_one(&st.db)
        .await?;
        let study =
            crate::routes::studies::participant_study(&st, c.id, mine.as_ref().map(|m| m.0))
                .await?;
        let proof = crate::routes::proof::required(&st, c.id).await?;
        items.push(json!({ "study": study, "proof_required": proof, "campaign_id": c.id, "title": c.title, "kind": c.kind, "objective": c.objective, "task_spec": c.task_spec, "evidence_spec": c.evidence_spec,
            "incentive": c.incentive_per_participant, "cities": c.cities, "ends_on": c.ends_on, "from": org.unwrap_or(owner),
            "spots_left": (c.target_participants as i64 - taken).max(0), "participation": mine.map(|(pid, s, has_proof)| json!({ "id": pid, "status": s, "has_proof": has_proof })) }));
    }
    Ok(Json(json!({ "items": items })))
}

#[derive(Deserialize)]
pub struct EnrolReq {
    pub device_fingerprint: String,
}

pub async fn enrol(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Json(r): Json<EnrolReq>,
) -> AppResult<Json<Value>> {
    ctx.require(&["participant"])?;
    let adult: Option<bool> =
        sqlx::query_scalar("SELECT is_adult FROM participant_profile WHERE profile_id = $1")
            .bind(ctx.profile_id)
            .fetch_optional(&st.db)
            .await?;
    if adult != Some(true) {
        return Err(AppError::Forbidden(
            "Complete your participant details (18+ only) before joining tasks.".into(),
        ));
    }
    let mut tx = st.db.begin().await?;
    let c: CampaignRow = sqlx::query_as(&format!(
        "SELECT {COLS} FROM campaign WHERE id = $1 FOR UPDATE"
    ))
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if !matches!(c.status.as_str(), "recruiting" | "live") {
        return Err(AppError::Conflict(
            "This campaign is not recruiting.".into(),
        ));
    }
    let taken: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM participation WHERE campaign_id = $1 AND status NOT IN ('rejected','withdrawn')",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if taken >= c.target_participants as i64 {
        return Err(AppError::Conflict(
            "All places in this campaign are taken.".into(),
        ));
    }
    let fp = sha256_hex(r.device_fingerprint.trim());
    let dup_device: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM participation WHERE campaign_id = $1 AND device_fingerprint = $2)").bind(id).bind(&fp).fetch_one(&mut *tx).await?;
    let pid = Uuid::now_v7();
    let status = if dup_device { "flagged" } else { "enrolled" };
    sqlx::query("INSERT INTO participation (id, campaign_id, participant_profile, device_fingerprint, status) VALUES ($1,$2,$3,$4,$5)")
        .bind(pid)
        .bind(id)
        .bind(ctx.profile_id)
        .bind(&fp)
        .bind(status)
        .execute(&mut *tx)
        .await
        .map_err(|e| match AppError::from(e) {
            AppError::Conflict(_) => AppError::Conflict("You have already joined this campaign.".into()),
            o => o,
        })?;
    crate::routes::studies::assign_arm(&mut tx, id, pid).await?;
    tx.commit().await?;
    Ok(Json(
        json!({ "id": pid, "status": status, "flag": if dup_device { Some("device_already_used_in_campaign") } else { None } }),
    ))
}

async fn my_participation(st: &AppState, ctx: &AuthCtx, pid: Uuid) -> AppResult<(Uuid, String)> {
    let r: Option<(Uuid, String)> = sqlx::query_as(
        "SELECT campaign_id, status FROM participation WHERE id = $1 AND participant_profile = $2",
    )
    .bind(pid)
    .bind(ctx.profile_id)
    .fetch_optional(&st.db)
    .await?;
    r.ok_or(AppError::NotFound)
}

pub async fn consent(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(pid): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let (_, status) = my_participation(&st, &ctx, pid).await?;
    if status == "flagged" {
        return Err(AppError::Conflict(
            "This entry is under review. We'll let you know if you can continue.".into(),
        ));
    }
    let next = participation_next(&status, "consent")?;
    sqlx::query("UPDATE participation SET status = $2, consent_at = now() WHERE id = $1")
        .bind(pid)
        .bind(next)
        .execute(&st.db)
        .await?;
    Ok(Json(json!({ "id": pid, "status": next })))
}

#[derive(Deserialize)]
pub struct SubmitReq {
    pub rating: i32,
    pub what_worked: String,
    pub what_to_improve: String,
    pub evidence: String,
    pub study_answers: Option<Value>,
}

pub async fn submit(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(pid): Path<Uuid>,
    Json(r): Json<SubmitReq>,
) -> AppResult<Json<Value>> {
    if !(1..=5).contains(&r.rating) {
        return Err(AppError::Unprocessable("Rating must be 1 to 5.".into()));
    }
    if r.what_worked.trim().len() < 5
        || r.what_to_improve.trim().len() < 5
        || r.evidence.trim().len() < 5
    {
        return Err(AppError::Unprocessable(
            "Please answer every question and describe your evidence.".into(),
        ));
    }
    let (cid, status) = my_participation(&st, &ctx, pid).await?;
    let mut next = participation_next(&status, "submit")?;
    let study =
        crate::routes::studies::check_answers(&st.db, cid, r.study_answers.as_ref()).await?;
    let (has_proof, proof_reused): (bool, bool) = sqlx::query_as(
        "SELECT proof_media IS NOT NULL, proof_reused FROM participation WHERE id = $1",
    )
    .bind(pid)
    .fetch_one(&st.db)
    .await?;
    if let Some(k) = crate::routes::proof::required(&st, cid).await? {
        if !has_proof {
            return Err(AppError::Unprocessable(format!(
                "Please add a {k} as proof of use before submitting."
            )));
        }
    }
    let mut tx = st.db.begin().await?;
    let hash = sha256_hex(&r.evidence.trim().to_lowercase());
    let dup: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM participation WHERE campaign_id = $1 AND evidence_hash = $2 AND id <> $3)").bind(cid).bind(&hash).bind(pid).fetch_one(&mut *tx).await?;
    if dup || proof_reused {
        next = "flagged";
    }
    sqlx::query("UPDATE participation SET status = $2, evidence_hash = $3 WHERE id = $1")
        .bind(pid)
        .bind(next)
        .bind(&hash)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO feedback_response (id, participation_id, rating, answers) VALUES ($1,$2,$3,$4)")
        .bind(Uuid::now_v7())
        .bind(pid)
        .bind(r.rating)
        .bind({
            let mut a = json!({ "what_worked": r.what_worked.trim(), "what_to_improve": r.what_to_improve.trim(), "evidence": r.evidence.trim() });
            if let Some(s) = study {
                a["study"] = Value::Object(s);
            }
            a
        })
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE campaign SET status = 'live' WHERE id = $1 AND status = 'recruiting'")
        .bind(cid)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(
        json!({ "id": pid, "status": next, "flag": if dup { Some("duplicate_evidence") } else if proof_reused { Some("proof_reused") } else { None } }),
    ))
}

/// Lead (or owner) view of participants. Phone numbers are never exposed.
pub async fn participants(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let c = load_campaign(&st.db, id).await?;
    if c.owner_profile != ctx.profile_id && c.lead_profile != Some(ctx.profile_id) {
        return Err(AppError::NotFound);
    }
    #[allow(clippy::type_complexity)]
    let rows: Vec<(Uuid, String, String, Option<chrono::DateTime<chrono::Utc>>, Option<i32>, Option<Value>, chrono::DateTime<chrono::Utc>, bool, bool)> = sqlx::query_as(
        "SELECT p.id, a.display_name, p.status, p.consent_at, f.rating, f.answers, p.created_at, p.proof_media IS NOT NULL, p.proof_reused
         FROM participation p JOIN role_profile rp ON rp.id = p.participant_profile JOIN account a ON a.id = rp.account_id
         LEFT JOIN feedback_response f ON f.participation_id = p.id WHERE p.campaign_id = $1 ORDER BY p.created_at",
    )
    .bind(id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(
        json!({ "items": rows.into_iter().map(|(pid, name, s, consent, rating, answers, at, has_proof, reused)| json!({
        "id": pid, "name": short_name(&name), "status": s, "consented": consent.is_some(), "rating": rating, "answers": answers, "joined_at": at,
        "has_proof": has_proof, "proof_reused": reused
    })).collect::<Vec<_>>(), "you": if c.owner_profile == ctx.profile_id { "owner" } else { "lead" } }),
    ))
}

#[derive(Deserialize)]
pub struct VerifyReq {
    pub approve: bool,
    pub reason: Option<String>,
}

/// Verifying a completion pays the participant's incentive from the funded pool (fee + GST recognised per completion).
pub async fn verify_participation(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(pid): Path<Uuid>,
    Json(r): Json<VerifyReq>,
) -> AppResult<Json<Value>> {
    let mut tx = st.db.begin().await?;
    let (cid, status, participant): (Uuid, String, Uuid) =
        sqlx::query_as("SELECT campaign_id, status, participant_profile FROM participation WHERE id = $1 FOR UPDATE").bind(pid).fetch_one(&mut *tx).await?;
    let c = load_campaign(&mut *tx, cid).await?;
    if c.owner_profile != ctx.profile_id && c.lead_profile != Some(ctx.profile_id) {
        return Err(AppError::NotFound);
    }
    if !r.approve {
        if r.reason
            .as_deref()
            .map(|x| x.trim().len() < 5)
            .unwrap_or(true)
        {
            return Err(AppError::Unprocessable(
                "Give a reason for rejecting this submission.".into(),
            ));
        }
        let next = participation_next(&status, "reject")?;
        sqlx::query("UPDATE participation SET status = $2 WHERE id = $1")
            .bind(pid)
            .bind(next)
            .execute(&mut *tx)
            .await?;
        audit::record(
            &mut tx,
            Some(ctx.account_id),
            "participation.rejected",
            &format!("participation:{pid}"),
            json!({ "reason": r.reason }),
        )
        .await?;
        tx.commit().await?;
        crate::routes::notifications::send(
            &st,
            participant,
            "task",
            &format!("Your submission for “{}” was not accepted", c.title),
            r.reason.as_deref().unwrap_or(""),
            Some("/tasks".into()),
        )
        .await;
        return Ok(Json(json!({ "id": pid, "status": next })));
    }
    participation_next(&status, "verify")?;
    let (inc, fee, gst) = per_participant(&c);
    let lines = vec![
        line(&format!("escrow:campaign:{cid}"), inc + fee + gst, 0),
        line(&format!("payable:{participant}"), 0, inc),
        line("platform:fees", 0, fee),
        line("tax:gst", 0, gst),
    ];
    let lines: Vec<Line> = lines
        .into_iter()
        .filter(|l| l.debit > 0 || l.credit > 0)
        .collect();
    post_ledger(
        &mut tx,
        "incentive",
        &format!("participation:{pid}"),
        &format!("incentive:{pid}"),
        &lines,
    )
    .await?;
    sqlx::query("UPDATE participation SET status = 'paid' WHERE id = $1")
        .bind(pid)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "participation.paid",
        &format!("participation:{pid}"),
        json!({ "incentive": inc }),
    )
    .await?;
    tx.commit().await?;
    crate::routes::notifications::send(
        &st,
        participant,
        "task",
        &format!("Verified — you've been paid for “{}”", c.title),
        "Thank you for your honest feedback.",
        Some("/tasks".into()),
    )
    .await;
    Ok(Json(
        json!({ "id": pid, "status": "paid", "incentive_paid": inc }),
    ))
}

// ---------------- T14: withdrawal, report, close ----------------

/// "Ravi Kumar" -> "Ravi K." — owners and leads see only what they need.
pub fn short_name(full: &str) -> String {
    let mut parts = full.split_whitespace();
    match (parts.next(), parts.last()) {
        (Some(f), Some(l)) => format!("{f} {}.", l.chars().next().unwrap_or(' ')),
        (Some(f), None) => f.to_string(),
        _ => "Participant".into(),
    }
}

pub async fn withdraw(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(pid): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let (_, status) = my_participation(&st, &ctx, pid).await?;
    let next = participation_next(&status, "withdraw")?;
    sqlx::query("UPDATE participation SET status = $2 WHERE id = $1")
        .bind(pid)
        .bind(next)
        .execute(&st.db)
        .await?;
    Ok(Json(json!({ "id": pid, "status": next })))
}

async fn pool_balance<'e, E: sqlx::PgExecutor<'e>>(ex: E, cid: Uuid) -> AppResult<(i64, i64)> {
    let (cr, dr): (Option<i64>, Option<i64>) = sqlx::query_as(
        "SELECT sum(credit)::bigint, sum(debit)::bigint FROM ledger_entry WHERE account = $1",
    )
    .bind(format!("escrow:campaign:{cid}"))
    .fetch_one(ex)
    .await?;
    Ok((cr.unwrap_or(0), cr.unwrap_or(0) - dr.unwrap_or(0)))
}

pub async fn report(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let c = load_campaign(&st.db, id).await?;
    if c.owner_profile != ctx.profile_id && c.lead_profile != Some(ctx.profile_id) {
        return Err(AppError::NotFound);
    }
    let statuses: Vec<(String, i64)> = sqlx::query_as(
        "SELECT status, count(*) FROM participation WHERE campaign_id = $1 GROUP BY status",
    )
    .bind(id)
    .fetch_all(&st.db)
    .await?;
    let n = |s: &[&str]| {
        statuses
            .iter()
            .filter(|(k, _)| s.contains(&k.as_str()))
            .map(|(_, v)| *v)
            .sum::<i64>()
    };
    let joined = n(&[
        "enrolled",
        "consented",
        "submitted",
        "verified",
        "paid",
        "flagged",
        "rejected",
        "withdrawn",
    ]);
    let fb: Vec<(i32, Value, chrono::DateTime<chrono::Utc>, String)> = sqlx::query_as(
        "SELECT f.rating, f.answers, f.created_at, p.status FROM feedback_response f JOIN participation p ON p.id = f.participation_id
         WHERE p.campaign_id = $1 AND p.status NOT IN ('rejected') ORDER BY f.created_at",
    )
    .bind(id)
    .fetch_all(&st.db)
    .await?;
    let mut dist = [0i64; 5];
    for (r, ..) in &fb {
        dist[(*r as usize).clamp(1, 5) - 1] += 1;
    }
    let sample = fb.len() as i64;
    let avg = if sample > 0 {
        Some((fb.iter().map(|f| f.0 as f64).sum::<f64>() / sample as f64 * 10.0).round() / 10.0)
    } else {
        None
    };
    let texts = |k: &str| {
        fb.iter()
            .filter_map(|f| f.1[k].as_str().map(str::to_string))
            .collect::<Vec<_>>()
    };
    let theme_json = |v: Vec<(String, usize)>| {
        v.into_iter()
            .map(|(w, c)| json!({ "theme": w, "mentions": c }))
            .collect::<Vec<_>>()
    };
    // Negative and mixed feedback is always preserved and shown.
    let critical: Vec<Value> = fb.iter().filter(|f| f.0 <= 3).map(|f| json!({ "rating": f.0, "what_to_improve": f.1["what_to_improve"], "what_worked": f.1["what_worked"] })).collect();
    let (funded, remaining) = pool_balance(&st.db, id).await?;
    let paid: Option<i64> = sqlx::query_scalar("SELECT sum(credit)::bigint FROM ledger_entry e JOIN ledger_txn t ON t.id = e.txn_id WHERE t.kind = 'incentive' AND t.reference IN (SELECT 'participation:' || id FROM participation WHERE campaign_id = $1) AND e.account LIKE 'payable:%'")
        .bind(id)
        .fetch_one(&st.db)
        .await?;
    let period = (fb.first().map(|f| f.2), fb.last().map(|f| f.2));
    Ok(Json(json!({
        "campaign_id": id, "title": c.title, "status": c.status, "cities": c.cities,
        "funnel": { "target": c.target_participants, "joined": joined, "consented": n(&["consented", "submitted", "verified", "paid"]),
                    "submitted": n(&["submitted", "verified", "paid", "flagged"]) , "verified_paid": n(&["verified", "paid"]), "flagged": n(&["flagged"]), "rejected": n(&["rejected"]), "withdrawn": n(&["withdrawn"]) },
        "ratings": { "average": avg, "distribution": dist },
        "themes": { "what_worked": theme_json(domain::campaign::themes(&texts("what_worked"), 6)), "to_improve": theme_json(domain::campaign::themes(&texts("what_to_improve"), 6)) },
        "critical_feedback": critical,
        "method": { "sample_size": sample, "collected_from": period.0, "collected_to": period.1, "completion_rule": c.completion_rule,
                    "caution": if sample < 30 { Some(format!("Small sample (n = {sample}). Treat findings as directional, not representative of the whole market.")) } else { None },
                    "note": "Participants were paid for completing the task, not for positive feedback. All responses are included regardless of sentiment." },
        "money": { "pool_funded": funded, "incentives_paid": paid.unwrap_or(0), "pool_remaining": remaining }
    })))
}

pub async fn close(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let mut tx = st.db.begin().await?;
    let c: CampaignRow = sqlx::query_as(&format!(
        "SELECT {COLS} FROM campaign WHERE id = $1 FOR UPDATE"
    ))
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    owner_of(&c, &ctx)?;
    let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM participation WHERE campaign_id = $1 AND status IN ('submitted','flagged')").bind(id).fetch_one(&mut *tx).await?;
    if pending > 0 {
        return Err(AppError::Conflict(format!(
            "{pending} submission(s) still need verification before closing."
        )));
    }
    let next = campaign_next(&c.status, "close")?;
    let (_, remaining) = pool_balance(&mut *tx, id).await?;
    if remaining > 0 {
        post_ledger(
            &mut tx,
            "refund",
            &format!("campaign:{id}"),
            &format!("pool-refund:{id}"),
            &[
                line(&format!("escrow:campaign:{id}"), remaining, 0),
                line(&format!("refund:{}", c.owner_profile), 0, remaining),
            ],
        )
        .await?;
    }
    sqlx::query("UPDATE campaign SET status = $2 WHERE id = $1")
        .bind(id)
        .bind(next)
        .execute(&mut *tx)
        .await?;
    if let Some(lead) = c.lead_profile {
        sqlx::query("UPDATE lead_profile SET completed_campaigns = completed_campaigns + 1 WHERE profile_id = $1").bind(lead).execute(&mut *tx).await?;
    }
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "campaign.closed",
        &format!("campaign:{id}"),
        json!({ "refunded": remaining }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(
        json!({ "id": id, "status": next, "refunded_unused_incentives": remaining }),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn short_names_hide_surnames() {
        assert_eq!(super::short_name("Ravi Kumar"), "Ravi K.");
        assert_eq!(super::short_name("Lakshmi Devi Reddy"), "Lakshmi R.");
        assert_eq!(super::short_name("Imran"), "Imran");
        assert_eq!(super::short_name("  "), "Participant");
    }
}
