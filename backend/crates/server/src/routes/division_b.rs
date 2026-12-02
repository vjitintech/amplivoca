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
    Ok(Json(
        json!({ "campaign_id": cid, "status": next, "deal_id": deal }),
    ))
}
