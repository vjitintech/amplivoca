//! T40: saved creator shortlists (with bulk invite to a brief) and reusable contract templates.
use axum::{
    extract::{Path, State},
    Json,
};
use domain::contracts::{compose, problems, Template};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::AuthCtx,
    error::{AppError, AppResult},
    state::AppState,
};

fn brand(ctx: &AuthCtx) -> AppResult<()> {
    ctx.require(&["business"])
}

async fn own_list(st: &AppState, ctx: &AuthCtx, id: Uuid) -> AppResult<String> {
    let name: Option<String> =
        sqlx::query_scalar("SELECT name FROM shortlist WHERE id = $1 AND owner_profile = $2")
            .bind(id)
            .bind(ctx.profile_id)
            .fetch_optional(&st.db)
            .await?;
    name.ok_or(AppError::NotFound)
}

pub async fn list(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    brand(&ctx)?;
    let rows: Vec<(Uuid, String, i64, Vec<Uuid>)> = sqlx::query_as(
        "SELECT s.id, s.name, count(i.creator_profile), COALESCE(array_agg(i.creator_profile) FILTER (WHERE i.creator_profile IS NOT NULL), '{}')
         FROM shortlist s LEFT JOIN shortlist_item i ON i.shortlist_id = s.id WHERE s.owner_profile = $1 GROUP BY s.id ORDER BY s.created_at DESC",
    )
    .bind(ctx.profile_id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(
        json!({ "items": rows.into_iter().map(|(id, n, c, members)| json!({ "id": id, "name": n, "count": c, "members": members })).collect::<Vec<_>>() }),
    ))
}

#[derive(Deserialize)]
pub struct NameReq {
    pub name: String,
}

pub async fn create(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Json(r): Json<NameReq>,
) -> AppResult<Json<Value>> {
    brand(&ctx)?;
    let name = r.name.trim();
    if !(2..=60).contains(&name.chars().count()) {
        return Err(AppError::Unprocessable(
            "Name the shortlist (2–60 characters).".into(),
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO shortlist (id, owner_profile, name) VALUES ($1,$2,$3)")
        .bind(id)
        .bind(ctx.profile_id)
        .bind(name)
        .execute(&st.db)
        .await
        .map_err(|e| match AppError::from(e) {
            AppError::Conflict(_) => {
                AppError::Conflict("You already have a shortlist with that name.".into())
            }
            o => o,
        })?;
    Ok(Json(
        json!({ "id": id, "name": name, "count": 0, "members": [] }),
    ))
}

pub async fn delete(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    brand(&ctx)?;
    own_list(&st, &ctx, id).await?;
    sqlx::query("DELETE FROM shortlist WHERE id = $1")
        .bind(id)
        .execute(&st.db)
        .await?;
    Ok(Json(json!({ "deleted": id })))
}

pub async fn get(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    brand(&ctx)?;
    let name = own_list(&st, &ctx, id).await?;
    #[allow(clippy::type_complexity)]
    let rows: Vec<(Uuid, String, Option<Uuid>, String, Vec<String>, Option<String>, i64, Option<i64>, Option<i64>, bool)> = sqlx::query_as(
        "SELECT i.creator_profile, a.display_name, a.avatar_media, i.note, c.tags, c.city,
                COALESCE((SELECT max(followers) FROM social_account s WHERE s.profile_id = i.creator_profile), 0),
                c.rate_min, c.rate_max, c.available
         FROM shortlist_item i JOIN role_profile rp ON rp.id = i.creator_profile JOIN account a ON a.id = rp.account_id
         JOIN creator_profile c ON c.profile_id = i.creator_profile WHERE i.shortlist_id = $1 ORDER BY i.added_at",
    )
    .bind(id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(json!({
        "id": id, "name": name,
        "items": rows.into_iter().map(|(p, n, av, note, tags, city, f, rmin, rmax, avail)| json!({
            "creator_profile": p, "display_name": n, "avatar_url": crate::routes::media::url(av), "note": note, "tags": tags, "city": city,
            "followers": f, "band": shared_kernel::follower_band(f), "rate_min": rmin, "rate_max": rmax, "available": avail,
        })).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
pub struct ItemReq {
    pub creator_profile: Uuid,
    #[serde(default)]
    pub note: String,
}

pub async fn add(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Json(r): Json<ItemReq>,
) -> AppResult<Json<Value>> {
    brand(&ctx)?;
    own_list(&st, &ctx, id).await?;
    let is_creator: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM creator_profile WHERE profile_id = $1)")
            .bind(r.creator_profile)
            .fetch_one(&st.db)
            .await?;
    if !is_creator {
        return Err(AppError::NotFound);
    }
    if r.note.chars().count() > 300 {
        return Err(AppError::Unprocessable(
            "Keep the note under 300 characters.".into(),
        ));
    }
    sqlx::query("INSERT INTO shortlist_item (shortlist_id, creator_profile, note) VALUES ($1,$2,$3) ON CONFLICT (shortlist_id, creator_profile) DO UPDATE SET note = EXCLUDED.note")
        .bind(id)
        .bind(r.creator_profile)
        .bind(r.note.trim())
        .execute(&st.db)
        .await?;
    get(State(st), ctx, Path(id)).await
}

pub async fn remove(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path((id, creator)): Path<(Uuid, Uuid)>,
) -> AppResult<Json<Value>> {
    brand(&ctx)?;
    own_list(&st, &ctx, id).await?;
    sqlx::query("DELETE FROM shortlist_item WHERE shortlist_id = $1 AND creator_profile = $2")
        .bind(id)
        .bind(creator)
        .execute(&st.db)
        .await?;
    get(State(st), ctx, Path(id)).await
}

#[derive(Deserialize)]
pub struct BulkInviteReq {
    pub brief_id: Uuid,
    #[serde(default)]
    pub message: String,
}

/// Invite everyone on a shortlist to one of your open briefs. Creators who are unavailable, unverified or
/// already invited are skipped and listed.
pub async fn invite_all(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Json(r): Json<BulkInviteReq>,
) -> AppResult<Json<Value>> {
    brand(&ctx)?;
    ctx.require_approved()?;
    own_list(&st, &ctx, id).await?;
    let brief: Option<(String, String)> =
        sqlx::query_as("SELECT title, status FROM brief WHERE id = $1 AND owner_profile = $2")
            .bind(r.brief_id)
            .bind(ctx.profile_id)
            .fetch_optional(&st.db)
            .await?;
    let (title, status) = brief.ok_or(AppError::NotFound)?;
    if status != "open" {
        return Err(AppError::Conflict("That brief is not open.".into()));
    }
    if r.message.chars().count() > 1000 {
        return Err(AppError::Unprocessable(
            "Message must be 1,000 characters or fewer.".into(),
        ));
    }
    let members: Vec<(Uuid, String, bool, String, bool)> = sqlx::query_as(
        "SELECT i.creator_profile, a.display_name, c.available, rp.verification_status,
                EXISTS (SELECT 1 FROM invitation v WHERE v.brief_id = $2 AND v.creator_profile = i.creator_profile)
         FROM shortlist_item i JOIN creator_profile c ON c.profile_id = i.creator_profile
         JOIN role_profile rp ON rp.id = i.creator_profile JOIN account a ON a.id = rp.account_id WHERE i.shortlist_id = $1",
    )
    .bind(id)
    .bind(r.brief_id)
    .fetch_all(&st.db)
    .await?;
    let brand_name = crate::routes::notifications::name_of(&st, ctx.profile_id).await;
    let (mut invited, mut skipped) = (vec![], vec![]);
    for (creator, name, available, vstatus, already) in members {
        let reason = if already {
            Some("already invited")
        } else if !available {
            Some("not taking new work")
        } else if vstatus != "approved" {
            Some("not verified yet")
        } else {
            None
        };
        if let Some(why) = reason {
            skipped.push(json!({ "creator_profile": creator, "name": name, "reason": why }));
            continue;
        }
        sqlx::query("INSERT INTO invitation (id, brief_id, creator_profile, message) VALUES ($1,$2,$3,$4) ON CONFLICT DO NOTHING")
            .bind(Uuid::now_v7())
            .bind(r.brief_id)
            .bind(creator)
            .bind(r.message.trim())
            .execute(&st.db)
            .await?;
        crate::routes::notifications::send(
            &st,
            creator,
            "invitation",
            &format!("{brand_name} invited you to “{title}”"),
            "Open Invitations to read the brief and accept or decline.",
            Some("/invitations".into()),
        )
        .await;
        invited.push(json!({ "creator_profile": creator, "name": name }));
    }
    Ok(Json(json!({ "invited": invited, "skipped": skipped })))
}

// ---------- contract templates ----------

type TplRow = (Uuid, Option<Uuid>, String, String, String, i32, i32, i32);

fn tpl_json(r: TplRow) -> Value {
    let (id, owner, name, d, u, review, rev, excl) = r;
    json!({ "id": id, "starter": owner.is_none(), "name": name, "deliverables": d, "usage_rights": u, "review_days": review,
            "revisions": rev, "exclusivity_days": excl,
            "deliverables_text": compose(&Template { deliverables: &d, revisions: rev, exclusivity_days: excl }) })
}

pub async fn templates(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    brand(&ctx)?;
    let rows: Vec<TplRow> = sqlx::query_as(
        "SELECT id, owner_profile, name, deliverables, usage_rights, review_days, revisions, exclusivity_days FROM contract_template
         WHERE owner_profile = $1 OR owner_profile IS NULL ORDER BY owner_profile NULLS LAST, created_at DESC",
    )
    .bind(ctx.profile_id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(
        json!({ "items": rows.into_iter().map(tpl_json).collect::<Vec<_>>() }),
    ))
}

#[derive(Deserialize)]
pub struct TplReq {
    pub name: String,
    pub deliverables: String,
    #[serde(default)]
    pub usage_rights: String,
    pub review_days: i32,
    pub revisions: i32,
    pub exclusivity_days: i32,
}

pub async fn create_template(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Json(r): Json<TplReq>,
) -> AppResult<Json<Value>> {
    brand(&ctx)?;
    let p = problems(
        &r.name,
        &r.deliverables,
        r.review_days,
        r.revisions,
        r.exclusivity_days,
    );
    if !p.is_empty() {
        return Err(AppError::Unprocessable(p.join(" ")));
    }
    if r.usage_rights.chars().count() > 1000 {
        return Err(AppError::Unprocessable(
            "Usage rights must be 1,000 characters or fewer.".into(),
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO contract_template (id, owner_profile, name, deliverables, usage_rights, review_days, revisions, exclusivity_days) VALUES ($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(id)
        .bind(ctx.profile_id)
        .bind(r.name.trim())
        .bind(r.deliverables.trim())
        .bind(r.usage_rights.trim())
        .bind(r.review_days)
        .bind(r.revisions)
        .bind(r.exclusivity_days)
        .execute(&st.db)
        .await?;
    Ok(Json(tpl_json((
        id,
        Some(ctx.profile_id),
        r.name.trim().into(),
        r.deliverables.trim().into(),
        r.usage_rights.trim().into(),
        r.review_days,
        r.revisions,
        r.exclusivity_days,
    ))))
}

pub async fn delete_template(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    brand(&ctx)?;
    let n = sqlx::query("DELETE FROM contract_template WHERE id = $1 AND owner_profile = $2")
        .bind(id)
        .bind(ctx.profile_id)
        .execute(&st.db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(json!({ "deleted": id })))
}
