//! T23: brand profile, the reviewer's document checklist, the admin stage board,
//! 4-monthly re-checks and the public "What we verified" view.
use axum::{
    extract::{Path, Query, State},
    Json,
};
use chrono::{NaiveDate, Utc};
use domain::brand_checks as bc;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    audit,
    auth::{AuthCtx, Authed},
    error::{AppError, AppResult},
    routes::{media, ownership},
    state::AppState,
};

fn today() -> NaiveDate {
    Utc::now().date_naive()
}

/// Creates any missing checklist rows for the organisation's entity type.
pub async fn ensure_items(db: &sqlx::PgPool, org: Uuid) -> AppResult<()> {
    let et: String = sqlx::query_scalar("SELECT entity_type FROM organisation WHERE id = $1")
        .bind(org)
        .fetch_one(db)
        .await?;
    for k in bc::items_for(&et) {
        sqlx::query(
            "INSERT INTO verification_item (org_id, item) VALUES ($1,$2) ON CONFLICT DO NOTHING",
        )
        .bind(org)
        .bind(k)
        .execute(db)
        .await?;
    }
    Ok(())
}

async fn checklist(db: &sqlx::PgPool, org: Uuid, private: bool) -> AppResult<Vec<Value>> {
    let et: String = sqlx::query_scalar("SELECT entity_type FROM organisation WHERE id = $1")
        .bind(org)
        .fetch_one(db)
        .await?;
    let rows: Vec<(
        String,
        String,
        Option<String>,
        Option<chrono::DateTime<Utc>>,
    )> = sqlx::query_as(
        "SELECT item, status, note, reviewed_at FROM verification_item WHERE org_id = $1",
    )
    .bind(org)
    .fetch_all(db)
    .await?;
    Ok(bc::items_for(&et)
        .into_iter()
        .filter_map(|k| {
            let r = rows.iter().find(|r| r.0 == k);
            let status = r.map(|r| r.1.clone()).unwrap_or_else(|| "pending".into());
            if !private && (status != "verified" || bc::is_private(k)) {
                return None;
            }
            let mut v = json!({ "item": k, "label": bc::label(k), "status": status, "reviewed_at": r.and_then(|r| r.3) });
            if private {
                v["guidance"] = json!(bc::guidance(k));
                v["note"] = json!(r.and_then(|r| r.2.clone()));
            }
            Some(v)
        })
        .collect())
}

// ---------- brand-owned profile fields ----------

#[derive(Deserialize)]
pub struct ProfileReq {
    #[serde(default)]
    pub about: String,
    pub website: Option<String>,
    pub city: Option<String>,
    pub founded_year: Option<i32>,
    pub contact_email: Option<String>,
}

pub async fn update_profile(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Json(r): Json<ProfileReq>,
) -> AppResult<Json<Value>> {
    ctx.require(&["business"])?;
    let mut p = vec![];
    if r.about.trim().chars().count() > 1500 {
        p.push("About must be 1,500 characters or fewer.");
    }
    let site = r
        .website
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if site.is_some_and(|s| {
        !(s.starts_with("https://") || s.starts_with("http://")) || s.contains(char::is_whitespace)
    }) {
        p.push("Website must be a full link starting with https://");
    }
    let email = r
        .contact_email
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if email.is_some_and(|e| {
        !e.contains('@') || !e.split('@').nth(1).unwrap_or("").contains('.') || e.contains(' ')
    }) {
        p.push("Enter a valid email address (Gmail and other personal emails are fine).");
    }
    if r.founded_year.is_some_and(|y| !(1800..=2100).contains(&y)) {
        p.push("Founded year looks wrong.");
    }
    if !p.is_empty() {
        return Err(AppError::Unprocessable(p.join(" ")));
    }
    let n = sqlx::query("UPDATE organisation SET about = $2, website = $3, city = $4, founded_year = $5, contact_email = $6 WHERE owner_profile = $1")
        .bind(ctx.profile_id)
        .bind(r.about.trim())
        .bind(site)
        .bind(r.city.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .bind(r.founded_year)
        .bind(email.map(str::to_lowercase))
        .execute(&st.db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(AppError::Conflict(
            "Register your organisation first.".into(),
        ));
    }
    Ok(Json(json!({ "ok": true })))
}

// ---------- public brand profile ----------

#[allow(clippy::type_complexity)]
type OrgRow = (
    Uuid,
    Uuid,
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<i32>,
    Option<Uuid>,
    Option<chrono::DateTime<Utc>>,
    Option<NaiveDate>,
    Option<String>,
    String,
    Option<String>,
);

const ORG_COLS: &str = "o.id, o.owner_profile, o.legal_name, o.brand_kind, o.entity_type, o.about, o.website, o.city, o.founded_year, o.logo_media,
    o.verified_at, o.next_check_on, o.gstin, rp.verification_status, o.contact_email";

/// Anyone signed in can view a brand by its profile id — creators use this to check who they work with.
pub async fn public_brand(
    State(st): State<AppState>,
    _a: Authed,
    Path(profile): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let o: Option<OrgRow> = sqlx::query_as(&format!(
        "SELECT {ORG_COLS} FROM organisation o JOIN role_profile rp ON rp.id = o.owner_profile WHERE o.owner_profile = $1"
    ))
    .bind(profile)
    .fetch_optional(&st.db)
    .await?;
    let Some((
        org,
        _,
        name,
        kind,
        et,
        about,
        website,
        city,
        founded,
        logo,
        vat,
        next,
        gstin,
        vstatus,
        _,
    )) = o
    else {
        return Err(AppError::NotFound);
    };
    let items = checklist(&st.db, org, false).await?;
    let gst_ok = items.iter().any(|i| i["item"] == "gst");
    let briefs: i64 = sqlx::query_scalar("SELECT count(*) FROM brief WHERE owner_profile = $1 AND status = 'open' AND visibility = 'public'")
        .bind(profile)
        .fetch_one(&st.db)
        .await?;
    let deals: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM deal WHERE owner_profile = $1 AND status = 'completed'",
    )
    .bind(profile)
    .fetch_one(&st.db)
    .await?;
    let rating: (Option<f64>, i64) =
        sqlx::query_as("SELECT avg(score)::float8, count(*) FROM rating WHERE ratee = $1")
            .bind(profile)
            .fetch_one(&st.db)
            .await?;
    Ok(Json(json!({
        "profile_id": profile, "name": name, "brand_kind": kind, "entity_type": et, "about": about, "website": website, "city": city,
        "founded_year": founded, "logo_url": media::url(logo), "verification_status": vstatus,
        "verified_at": vat, "next_check_on": next, "recheck": bc::recheck_state(next, today()),
        "gstin_masked": if gst_ok { gstin.map(|g| format!("{}{}", "•".repeat(g.len().saturating_sub(4)), &g[g.len().saturating_sub(4)..])) } else { None },
        "verified_items": items,
        "links": ownership::links_json(&st, org, true).await?,
        "open_briefs": briefs, "completed_deals": deals,
        "rating": { "average": rating.0, "count": rating.1 },
        "trust": crate::routes::trust::trust_json(&st, profile).await?,
    })))
}

// ---------- admin board ----------

#[derive(Deserialize)]
pub struct BoardQ {
    pub stage: Option<String>,
}

/// Stage of a brand's verification, as shown on the admin board.
fn stage(case: &str, reviewed: i64, next: Option<NaiveDate>) -> &'static str {
    match case {
        "approved" if matches!(bc::recheck_state(next, today()), "due_soon" | "overdue") => {
            "recheck_due"
        }
        "approved" => "approved",
        "rejected" | "suspended" => "rejected",
        "needs_info" => "needs_info",
        _ if reviewed > 0 => "under_review",
        _ => "submitted",
    }
}

pub async fn board(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Query(q): Query<BoardQ>,
) -> AppResult<Json<Value>> {
    ctx.require(&["admin"])?;
    #[allow(clippy::type_complexity)]
    let rows: Vec<(Uuid, Uuid, String, String, String, Option<NaiveDate>, Option<chrono::DateTime<Utc>>, i64, i64, chrono::DateTime<Utc>)> = sqlx::query_as(
        "SELECT o.id, o.owner_profile, o.legal_name, o.entity_type, rp.verification_status, o.next_check_on, o.verified_at,
                (SELECT count(*) FROM verification_item i WHERE i.org_id = o.id AND i.status <> 'pending'),
                (SELECT count(*) FROM verification_item i WHERE i.org_id = o.id),
                o.created_at
           FROM organisation o JOIN role_profile rp ON rp.id = o.owner_profile
          ORDER BY o.next_check_on NULLS LAST, o.created_at DESC LIMIT 500",
    )
    .fetch_all(&st.db)
    .await?;
    let mut counts = std::collections::BTreeMap::<&str, i64>::new();
    let mut items = vec![];
    for (org, pid, name, et, status, next, vat, done, total, at) in rows {
        let total = if total == 0 {
            bc::items_for(&et).len() as i64
        } else {
            total
        };
        let sg = stage(&status, done, next);
        *counts.entry(sg).or_default() += 1;
        if q.stage.as_deref().is_none_or(|s| s == sg) {
            items.push(json!({ "org_id": org, "profile_id": pid, "name": name, "entity_type": et, "stage": sg, "status": status,
                "checked": done, "total": total, "next_check_on": next, "verified_at": vat, "submitted_at": at }));
        }
    }
    Ok(Json(json!({ "counts": counts, "items": items })))
}

pub async fn admin_brand(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(org): Path<Uuid>,
) -> AppResult<Json<Value>> {
    ctx.require(&["admin"])?;
    ensure_items(&st.db, org).await?;
    let o: OrgRow = sqlx::query_as(&format!("SELECT {ORG_COLS} FROM organisation o JOIN role_profile rp ON rp.id = o.owner_profile WHERE o.id = $1"))
        .bind(org)
        .fetch_optional(&st.db)
        .await?
        .ok_or(AppError::NotFound)?;
    let case: Option<(Uuid, String, Option<String>)> = sqlx::query_as(
        "SELECT id, status, reason FROM verification_case WHERE profile_id = $1 AND check_type = 'kyb' ORDER BY created_at DESC LIMIT 1",
    )
    .bind(o.1)
    .fetch_optional(&st.db)
    .await?;
    let ids: (
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    ) = sqlx::query_as("SELECT cin, pan, udyam, dpiit FROM organisation WHERE id = $1")
        .bind(org)
        .fetch_one(&st.db)
        .await?;
    Ok(Json(json!({
        "org_id": org, "profile_id": o.1, "name": o.2, "brand_kind": o.3, "entity_type": o.4, "about": o.5, "website": o.6, "city": o.7,
        "founded_year": o.8, "logo_url": media::url(o.9), "verified_at": o.10, "next_check_on": o.11, "gstin": o.12, "status": o.13, "contact_email": o.14,
        "cin": ids.0, "pan": ids.1, "udyam": ids.2, "dpiit": ids.3,
        "case": case.map(|(id, s, r)| json!({ "id": id, "status": s, "reason": r })),
        "checklist": checklist(&st.db, org, true).await?,
        "links": ownership::links_json(&st, org, false).await?,
    })))
}

#[derive(Deserialize)]
pub struct ItemReq {
    pub status: String,
    #[serde(default)]
    pub note: String,
}

pub async fn set_item(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path((org, item)): Path<(Uuid, String)>,
    Json(r): Json<ItemReq>,
) -> AppResult<Json<Value>> {
    ctx.require(&["admin"])?;
    let et: Option<String> =
        sqlx::query_scalar("SELECT entity_type FROM organisation WHERE id = $1")
            .bind(org)
            .fetch_optional(&st.db)
            .await?;
    let et = et.ok_or(AppError::NotFound)?;
    if !bc::items_for(&et).contains(&item.as_str()) {
        return Err(AppError::Unprocessable(
            "That check does not apply to this type of organisation.".into(),
        ));
    }
    if !bc::STATUSES.contains(&r.status.as_str()) {
        return Err(AppError::Unprocessable(
            "Status must be pending, verified, not_provided or not_applicable.".into(),
        ));
    }
    let mut tx = st.db.begin().await?;
    sqlx::query(
        "INSERT INTO verification_item (org_id, item, status, note, reviewed_by, reviewed_at) VALUES ($1,$2,$3,NULLIF($4,''),$5, now())
         ON CONFLICT (org_id, item) DO UPDATE SET status = $3, note = NULLIF($4,''), reviewed_by = $5, reviewed_at = now()",
    )
    .bind(org)
    .bind(&item)
    .bind(&r.status)
    .bind(r.note.trim())
    .bind(ctx.account_id)
    .execute(&mut *tx)
    .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "verification.item",
        &format!("organisation:{org}"),
        json!({ "item": item, "status": r.status }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "item": item, "status": r.status })))
}

/// Records a completed 4-monthly re-check (all items reviewed again) and sets the next date.
pub async fn complete_recheck(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(org): Path<Uuid>,
) -> AppResult<Json<Value>> {
    ctx.require(&["admin"])?;
    let status: Option<String> = sqlx::query_scalar("SELECT rp.verification_status FROM organisation o JOIN role_profile rp ON rp.id = o.owner_profile WHERE o.id = $1")
        .bind(org)
        .fetch_optional(&st.db)
        .await?;
    match status.as_deref() {
        None => return Err(AppError::NotFound),
        Some("approved") => {}
        Some(_) => {
            return Err(AppError::Conflict(
                "Only approved brands are re-checked; review this brand first.".into(),
            ))
        }
    }
    let next = bc::next_check(today());
    let mut tx = st.db.begin().await?;
    sqlx::query("UPDATE organisation SET verified_at = now(), next_check_on = $2 WHERE id = $1")
        .bind(org)
        .bind(next)
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "verification.rechecked",
        &format!("organisation:{org}"),
        json!({ "next_check_on": next }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "next_check_on": next })))
}

/// Called when a KYB case is approved: stamps the verification date and the next re-check.
pub async fn on_approved(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    profile: Uuid,
) -> AppResult<()> {
    sqlx::query(
        "UPDATE organisation SET verified_at = now(), next_check_on = $2 WHERE owner_profile = $1",
    )
    .bind(profile)
    .bind(bc::next_check(today()))
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Blocks new briefs/campaigns when the 4-monthly re-check is overdue.
pub async fn require_current(st: &AppState, profile: Uuid) -> AppResult<()> {
    let next: Option<NaiveDate> =
        sqlx::query_scalar("SELECT next_check_on FROM organisation WHERE owner_profile = $1")
            .bind(profile)
            .fetch_optional(&st.db)
            .await?
            .flatten();
    if bc::recheck_state(next, today()) == "overdue" {
        return Err(AppError::Forbidden(
            "Your 4-monthly re-verification is overdue. Existing deals continue, but new briefs and campaigns are paused until our team completes the re-check.".into(),
        ));
    }
    Ok(())
}
