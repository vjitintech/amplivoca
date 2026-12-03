//! T43: team accounts and agencies. The brand owner (or a team admin) invites people by phone with a role;
//! they accept from their own account and can then switch into the brand. One person can serve many brands.
use axum::{
    extract::{Path, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    audit,
    auth::{AuthCtx, Authed},
    error::{AppError, AppResult},
    routes::identity::normalise_phone,
    state::AppState,
};

const ROLES: &[&str] = &["admin", "manager", "viewer"];

fn can_manage(ctx: &AuthCtx) -> AppResult<()> {
    ctx.require(&["business"])?;
    match ctx.team_role.as_deref() {
        None | Some("admin") => Ok(()),
        _ => Err(AppError::Forbidden(
            "Only the owner or a team admin can manage the team.".into(),
        )),
    }
}

async fn team_json(st: &AppState, org: Uuid) -> AppResult<Value> {
    let owner: (String, String) = sqlx::query_as("SELECT a.display_name, a.phone FROM role_profile rp JOIN account a ON a.id = rp.account_id WHERE rp.id = $1")
        .bind(org)
        .fetch_one(&st.db)
        .await?;
    let rows: Vec<(Uuid, String, Option<String>, String, String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "SELECT tm.id, tm.phone, a.display_name, tm.role, tm.status, tm.created_at FROM team_member tm LEFT JOIN account a ON a.id = tm.account_id
         WHERE tm.org_profile = $1 AND tm.status IN ('invited','active') ORDER BY tm.created_at",
    )
    .bind(org)
    .fetch_all(&st.db)
    .await?;
    let mask = |p: &str| {
        format!(
            "{}••••{}",
            &p[..p.len().min(5)],
            &p[p.len().saturating_sub(2)..]
        )
    };
    Ok(json!({
        "owner": { "name": owner.0, "phone": mask(&owner.1) },
        "members": rows.into_iter().map(|(id, phone, name, role, status, at)| json!({ "id": id, "phone": mask(&phone), "name": name, "role": role, "status": status, "invited_at": at })).collect::<Vec<_>>(),
        "roles": {
            "admin": "Everything the owner can do, including payments and the team.",
            "manager": "Briefs, campaigns, offers, drafts and results — but no payments, wallet, organisation details or team changes.",
            "viewer": "Can see everything, change nothing.",
        },
    }))
}

pub async fn get(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    ctx.require(&["business"])?;
    let mut v = team_json(&st, ctx.profile_id).await?;
    v["you"] = json!(ctx.team_role.as_deref().unwrap_or("owner"));
    Ok(Json(v))
}

#[derive(Deserialize)]
pub struct InviteReq {
    pub phone: String,
    pub role: String,
}

pub async fn invite(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Json(r): Json<InviteReq>,
) -> AppResult<Json<Value>> {
    can_manage(&ctx)?;
    if !ROLES.contains(&r.role.as_str()) {
        return Err(AppError::Unprocessable(
            "Role must be admin, manager or viewer.".into(),
        ));
    }
    let phone = normalise_phone(&r.phone)?;
    let owner_phone: String = sqlx::query_scalar("SELECT a.phone FROM role_profile rp JOIN account a ON a.id = rp.account_id WHERE rp.id = $1")
        .bind(ctx.profile_id)
        .fetch_one(&st.db)
        .await?;
    if phone == owner_phone {
        return Err(AppError::Unprocessable("That's the owner's number.".into()));
    }
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM team_member WHERE org_profile = $1 AND status IN ('invited','active')")
        .bind(ctx.profile_id)
        .fetch_one(&st.db)
        .await?;
    if n >= 25 {
        return Err(AppError::Conflict("Up to 25 teammates per brand.".into()));
    }
    let mut tx = st.db.begin().await?;
    sqlx::query(
        "INSERT INTO team_member (id, org_profile, phone, role, invited_by) VALUES ($1,$2,$3,$4,$5)
         ON CONFLICT (org_profile, phone) DO UPDATE SET role = EXCLUDED.role,
           status = CASE WHEN team_member.status = 'active' THEN 'active' ELSE 'invited' END",
    )
    .bind(Uuid::now_v7())
    .bind(ctx.profile_id)
    .bind(&phone)
    .bind(&r.role)
    .bind(ctx.account_id)
    .execute(&mut *tx)
    .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "team.invited",
        &format!("profile:{}", ctx.profile_id),
        json!({ "role": r.role }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(team_json(&st, ctx.profile_id).await?))
}

#[derive(Deserialize)]
pub struct RoleReq {
    pub role: String,
}

pub async fn set_role(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Json(r): Json<RoleReq>,
) -> AppResult<Json<Value>> {
    can_manage(&ctx)?;
    if !ROLES.contains(&r.role.as_str()) {
        return Err(AppError::Unprocessable(
            "Role must be admin, manager or viewer.".into(),
        ));
    }
    let n = sqlx::query("UPDATE team_member SET role = $3 WHERE id = $1 AND org_profile = $2 AND status IN ('invited','active')")
        .bind(id)
        .bind(ctx.profile_id)
        .bind(&r.role)
        .execute(&st.db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(team_json(&st, ctx.profile_id).await?))
}

pub async fn remove(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    can_manage(&ctx)?;
    let n = sqlx::query("UPDATE team_member SET status = 'removed' WHERE id = $1 AND org_profile = $2 AND status IN ('invited','active')")
        .bind(id)
        .bind(ctx.profile_id)
        .execute(&st.db)
        .await?
        .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(team_json(&st, ctx.profile_id).await?))
}

/// GET /me/team-invites — invitations waiting for the signed-in person's phone number.
pub async fn my_invites(State(st): State<AppState>, a: Authed) -> AppResult<Json<Value>> {
    let rows: Vec<(Uuid, String, String)> = sqlx::query_as(
        "SELECT tm.id, tm.role, COALESCE(o.legal_name, ad.display_name) FROM team_member tm
         JOIN account me ON me.id = $1 AND me.phone = tm.phone
         JOIN role_profile rp ON rp.id = tm.org_profile JOIN account ad ON ad.id = rp.account_id
         LEFT JOIN organisation o ON o.owner_profile = rp.id
         WHERE tm.status = 'invited' ORDER BY tm.created_at DESC",
    )
    .bind(a.account_id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(
        json!({ "items": rows.into_iter().map(|(id, role, org)| json!({ "id": id, "role": role, "brand": org })).collect::<Vec<_>>() }),
    ))
}

#[derive(Deserialize)]
pub struct AnswerReq {
    pub accept: bool,
}

pub async fn answer(
    State(st): State<AppState>,
    a: Authed,
    Path(id): Path<Uuid>,
    Json(r): Json<AnswerReq>,
) -> AppResult<Json<Value>> {
    let n = sqlx::query(
        "UPDATE team_member tm SET status = $3, account_id = CASE WHEN $3 = 'active' THEN $2 ELSE NULL END,
                accepted_at = CASE WHEN $3 = 'active' THEN now() ELSE NULL END
         FROM account me WHERE tm.id = $1 AND me.id = $2 AND me.phone = tm.phone AND tm.status = 'invited'",
    )
    .bind(id)
    .bind(a.account_id)
    .bind(if r.accept { "active" } else { "declined" })
    .execute(&st.db)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(AppError::NotFound);
    }
    Ok(Json(
        crate::routes::identity::me_json(&st, a.account_id).await?,
    ))
}
