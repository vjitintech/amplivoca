//! T22: proving an account or link belongs to its owner. Amplivoca issues a short code;
//! the owner puts it in their bio / pinned post / website; an admin opens the public link,
//! confirms the code is there and records the result. Anyone can re-check the same link.
use axum::{
    extract::{Path, State},
    Json,
};
use rand::Rng;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    audit,
    auth::AuthCtx,
    error::{AppError, AppResult},
    routes::profiles::BRAND_LINKS,
    state::AppState,
};

const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789"; // no 0/O, 1/I

pub fn new_code() -> String {
    let mut r = rand::thread_rng();
    let s: String = (0..5)
        .map(|_| ALPHABET[r.gen_range(0..ALPHABET.len())] as char)
        .collect();
    format!("AMPV-{s}")
}

fn instructions(code: &str, is_site: bool) -> String {
    if is_site {
        format!("Add the text {code} anywhere on your website's home or about page (or a meta tag: <meta name=\"amplivoca-verify\" content=\"{code}\">), then tap \"I've added it\".")
    } else {
        format!("Add {code} to your bio, or pin a post that says \"I'm on Amplivoca — {code}\". Then tap \"I've added it\". You can remove it after we confirm.")
    }
}

#[derive(Clone, Copy)]
enum Target {
    Social,
    BrandLink,
}

impl Target {
    fn table(self) -> &'static str {
        match self {
            Target::Social => "social_account",
            Target::BrandLink => "brand_link",
        }
    }
}

/// Confirms the caller owns the row; returns (current code, ownership, is_site).
async fn owned(
    st: &AppState,
    ctx: &AuthCtx,
    t: Target,
    id: Uuid,
) -> AppResult<(Option<String>, String, bool)> {
    let row: Option<(Option<String>, String, String)> = match t {
        Target::Social => {
            ctx.require(&["creator"])?;
            sqlx::query_as("SELECT verify_code, ownership, platform FROM social_account WHERE id = $1 AND profile_id = $2")
                .bind(id)
                .bind(ctx.profile_id)
                .fetch_optional(&st.db)
                .await?
        }
        Target::BrandLink => {
            ctx.require(&["business"])?;
            sqlx::query_as(
                "SELECT l.verify_code, l.ownership, l.kind FROM brand_link l JOIN organisation o ON o.id = l.org_id
                 WHERE l.id = $1 AND o.owner_profile = $2",
            )
            .bind(id)
            .bind(ctx.profile_id)
            .fetch_optional(&st.db)
            .await?
        }
    };
    let (code, own, kind) = row.ok_or(AppError::NotFound)?;
    Ok((code, own, kind == "website"))
}

async fn issue(st: &AppState, ctx: &AuthCtx, t: Target, id: Uuid) -> AppResult<Json<Value>> {
    let (code, own, site) = owned(st, ctx, t, id).await?;
    if own == "verified" {
        return Err(AppError::Conflict("This link is already verified.".into()));
    }
    let code = match code {
        Some(c) if own != "failed" => c,
        _ => new_code(),
    };
    sqlx::query(&format!("UPDATE {} SET verify_code = $2, ownership = 'code_issued', ownership_note = NULL WHERE id = $1", t.table()))
        .bind(id)
        .bind(&code)
        .execute(&st.db)
        .await?;
    Ok(Json(
        json!({ "id": id, "code": code, "ownership": "code_issued", "instructions": instructions(&code, site) }),
    ))
}

async fn ready(st: &AppState, ctx: &AuthCtx, t: Target, id: Uuid) -> AppResult<Json<Value>> {
    let (code, own, _) = owned(st, ctx, t, id).await?;
    if code.is_none() || own != "code_issued" {
        return Err(AppError::Conflict("Get a verification code first.".into()));
    }
    let mut tx = st.db.begin().await?;
    sqlx::query(&format!(
        "UPDATE {} SET ownership = 'pending_review' WHERE id = $1",
        t.table()
    ))
    .bind(id)
    .execute(&mut *tx)
    .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "ownership.submitted",
        &format!("{}:{id}", t.table()),
        json!({}),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "ownership": "pending_review" })))
}

pub async fn social_code(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    issue(&st, &ctx, Target::Social, id).await
}
pub async fn social_ready(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    ready(&st, &ctx, Target::Social, id).await
}
pub async fn link_code(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    issue(&st, &ctx, Target::BrandLink, id).await
}
pub async fn link_ready(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    ready(&st, &ctx, Target::BrandLink, id).await
}

// ---------- brand links ----------

#[derive(Deserialize)]
pub struct LinkReq {
    pub kind: String,
    pub url: String,
}

async fn my_org(st: &AppState, ctx: &AuthCtx) -> AppResult<Uuid> {
    ctx.require(&["business"])?;
    sqlx::query_scalar("SELECT id FROM organisation WHERE owner_profile = $1")
        .bind(ctx.profile_id)
        .fetch_optional(&st.db)
        .await?
        .ok_or_else(|| AppError::Conflict("Register your organisation before adding links.".into()))
}

pub async fn links_json(st: &AppState, org: Uuid, public: bool) -> AppResult<Value> {
    let rows: Vec<(Uuid, String, String, String, Option<String>, Option<chrono::DateTime<chrono::Utc>>)> = sqlx::query_as(
        "SELECT id, kind, url, ownership, verify_code, ownership_at FROM brand_link WHERE org_id = $1 ORDER BY created_at",
    )
    .bind(org)
    .fetch_all(&st.db)
    .await?;
    Ok(json!(rows
        .into_iter()
        .map(|(id, k, u, o, c, at)| {
            let mut v =
                json!({ "id": id, "kind": k, "url": u, "ownership": o, "ownership_at": at });
            if !public {
                v["code"] = json!(c);
            }
            v
        })
        .collect::<Vec<_>>()))
}

pub async fn list_links(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    let org = my_org(&st, &ctx).await?;
    Ok(Json(json!({ "items": links_json(&st, org, false).await? })))
}

pub async fn add_link(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Json(r): Json<LinkReq>,
) -> AppResult<Json<Value>> {
    let org = my_org(&st, &ctx).await?;
    let kind = r.kind.trim().to_lowercase();
    if !BRAND_LINKS.contains(&kind.as_str()) {
        return Err(AppError::Unprocessable("Unsupported link type.".into()));
    }
    let url = r.url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://"))
        || url.len() > 300
        || url.contains(char::is_whitespace)
    {
        return Err(AppError::Unprocessable(
            "Enter a full link starting with https://".into(),
        ));
    }
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM brand_link WHERE org_id = $1")
        .bind(org)
        .fetch_one(&st.db)
        .await?;
    if n >= 15 {
        return Err(AppError::Unprocessable(
            "You can add up to 15 links.".into(),
        ));
    }
    sqlx::query("INSERT INTO brand_link (id, org_id, kind, url) VALUES ($1,$2,$3,$4)")
        .bind(Uuid::now_v7())
        .bind(org)
        .bind(&kind)
        .bind(url)
        .execute(&st.db)
        .await
        .map_err(|e| match AppError::from(e) {
            AppError::Conflict(_) => AppError::Conflict("That link is already added.".into()),
            o => o,
        })?;
    Ok(Json(json!({ "items": links_json(&st, org, false).await? })))
}

pub async fn delete_link(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let org = my_org(&st, &ctx).await?;
    sqlx::query("DELETE FROM brand_link WHERE id = $1 AND org_id = $2")
        .bind(id)
        .bind(org)
        .execute(&st.db)
        .await?;
    Ok(Json(json!({ "items": links_json(&st, org, false).await? })))
}

// ---------- admin ----------

pub async fn admin_queue(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    ctx.require(&["admin"])?;
    let rows: Vec<(Uuid, String, String, String, String, Option<String>, String)> = sqlx::query_as(
        "SELECT s.id, 'social', s.platform, s.url, a.display_name, s.verify_code, '@' || s.handle
           FROM social_account s JOIN role_profile rp ON rp.id = s.profile_id JOIN account a ON a.id = rp.account_id
          WHERE s.ownership = 'pending_review'
         UNION ALL
         SELECT l.id, 'brand_link', l.kind, l.url, o.legal_name, l.verify_code, l.kind
           FROM brand_link l JOIN organisation o ON o.id = l.org_id
          WHERE l.ownership = 'pending_review'",
    )
    .fetch_all(&st.db)
    .await?;
    Ok(Json(
        json!({ "items": rows.into_iter().map(|(id, t, k, u, who, code, label)| json!({
        "id": id, "target": t, "kind": k, "url": u, "owner": who, "code": code, "label": label })).collect::<Vec<_>>() }),
    ))
}

#[derive(Deserialize)]
pub struct DecideReq {
    pub target: String,
    pub found: bool,
    #[serde(default)]
    pub note: String,
}

pub async fn admin_decide(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Json(r): Json<DecideReq>,
) -> AppResult<Json<Value>> {
    ctx.require(&["admin"])?;
    let t = match r.target.as_str() {
        "social" => Target::Social,
        "brand_link" => Target::BrandLink,
        _ => return Err(AppError::Unprocessable("Unknown target.".into())),
    };
    if !r.found && r.note.trim().len() < 5 {
        return Err(AppError::Unprocessable(
            "Say what was wrong so the owner can fix it.".into(),
        ));
    }
    let next = if r.found { "verified" } else { "failed" };
    let mut tx = st.db.begin().await?;
    let n = sqlx::query(&format!(
        "UPDATE {} SET ownership = $2, ownership_note = NULLIF($3, ''), ownership_at = now() WHERE id = $1 AND ownership = 'pending_review'",
        t.table()
    ))
    .bind(id)
    .bind(next)
    .bind(r.note.trim())
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(AppError::Conflict(
            "This check is not waiting for review.".into(),
        ));
    }
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        &format!("ownership.{next}"),
        &format!("{}:{id}", t.table()),
        json!({ "note": r.note.trim() }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "ownership": next })))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codes_are_readable_and_unambiguous() {
        for _ in 0..200 {
            let c = new_code();
            assert!(c.starts_with("AMPV-") && c.len() == 10);
            assert!(!c[5..].contains(['0', 'O', '1', 'I']));
        }
    }
}
