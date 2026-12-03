use axum::{extract::State, Json};
use chrono::{Duration, Utc};
use rand::Rng;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::{issue_access, sha256_hex, AuthCtx, Authed, ACCESS_TTL_SECS, REFRESH_TTL_DAYS},
    error::{AppError, AppResult},
    state::AppState,
};

const OTP_TTL_MIN: i64 = 5;
const OTP_MAX_ATTEMPTS: i32 = 5;
const OTP_MAX_REQUESTS_PER_10_MIN: i64 = 3;

pub fn normalise_phone(raw: &str) -> AppResult<String> {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    let e164 = match digits.len() {
        10 => format!("+91{digits}"),
        12 if digits.starts_with("91") => format!("+{digits}"),
        11..=15 if raw.trim_start().starts_with('+') => format!("+{digits}"),
        _ => {
            return Err(AppError::Unprocessable(
                "Enter a valid mobile number.".into(),
            ))
        }
    };
    Ok(e164)
}

#[derive(Deserialize)]
pub struct OtpRequest {
    pub phone: String,
}

pub async fn otp_request(
    State(st): State<AppState>,
    Json(req): Json<OtpRequest>,
) -> AppResult<Json<Value>> {
    let phone = normalise_phone(&req.phone)?;
    let recent: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM otp_challenge WHERE phone = $1 AND expires_at > now() - interval '5 minutes'",
    )
    .bind(&phone)
    .fetch_one(&st.db)
    .await?;
    if recent >= OTP_MAX_REQUESTS_PER_10_MIN {
        return Err(AppError::RateLimited);
    }
    let code = format!("{:06}", rand::thread_rng().gen_range(0..1_000_000));
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO otp_challenge (id, phone, code_hash, expires_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(id)
    .bind(&phone)
    .bind(sha256_hex(&format!("{code}:{}", st.cfg.otp_pepper)))
    .bind(Utc::now() + Duration::minutes(OTP_TTL_MIN))
    .execute(&st.db)
    .await?;
    // Production: send via DLT-registered SMS template. Dev: return the code for testing.
    let mut body = json!({ "sent": true, "phone": phone, "expires_in": OTP_TTL_MIN * 60 });
    if st.cfg.show_otp() {
        body["dev_code"] = json!(code);
    }
    Ok(Json(body))
}

#[derive(Deserialize)]
pub struct OtpVerify {
    pub phone: String,
    pub code: String,
    pub display_name: Option<String>,
}

pub async fn otp_verify(
    State(st): State<AppState>,
    Json(req): Json<OtpVerify>,
) -> AppResult<Json<Value>> {
    let phone = normalise_phone(&req.phone)?;
    let ch: Option<(Uuid, String, i32, chrono::DateTime<Utc>)> = sqlx::query_as(
        "SELECT id, code_hash, attempts, expires_at FROM otp_challenge
         WHERE phone = $1 AND consumed_at IS NULL ORDER BY expires_at DESC LIMIT 1",
    )
    .bind(&phone)
    .fetch_optional(&st.db)
    .await?;
    let (cid, hash, attempts, expires) =
        ch.ok_or_else(|| AppError::Gone("Request a new code.".into()))?;
    if expires < Utc::now() {
        return Err(AppError::Gone(
            "This code has expired. Request a new one.".into(),
        ));
    }
    if attempts >= OTP_MAX_ATTEMPTS {
        return Err(AppError::Gone(
            "Too many attempts. Request a new code.".into(),
        ));
    }
    if sha256_hex(&format!("{}:{}", req.code.trim(), st.cfg.otp_pepper)) != hash {
        sqlx::query("UPDATE otp_challenge SET attempts = attempts + 1 WHERE id = $1")
            .bind(cid)
            .execute(&st.db)
            .await?;
        return Err(AppError::Unauthorized);
    }
    let mut tx = st.db.begin().await?;
    sqlx::query("UPDATE otp_challenge SET consumed_at = now() WHERE id = $1")
        .bind(cid)
        .execute(&mut *tx)
        .await?;
    let existing: Option<Uuid> = sqlx::query_scalar("SELECT id FROM account WHERE phone = $1")
        .bind(&phone)
        .fetch_optional(&mut *tx)
        .await?;
    let (account_id, is_new) = match existing {
        Some(id) => (id, false),
        None => {
            let name = req
                .display_name
                .as_deref()
                .map(str::trim)
                .filter(|n| n.len() >= 2)
                .unwrap_or("New member");
            let id = Uuid::now_v7();
            sqlx::query("INSERT INTO account (id, phone, display_name) VALUES ($1, $2, $3)")
                .bind(id)
                .bind(&phone)
                .bind(name)
                .execute(&mut *tx)
                .await?;
            (id, true)
        }
    };
    let refresh = new_refresh(&mut tx, account_id).await?;
    tx.commit().await?;
    let mut me = me_json(&st, account_id).await?;
    me["access_token"] = json!(issue_access(&st.cfg.jwt_secret, account_id)?);
    me["refresh_token"] = json!(refresh);
    me["expires_in"] = json!(ACCESS_TTL_SECS);
    me["is_new"] = json!(is_new);
    Ok(Json(me))
}

async fn new_refresh(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    account: Uuid,
) -> AppResult<String> {
    let raw: [u8; 32] = rand::thread_rng().gen();
    let token = hex::encode(raw);
    sqlx::query("INSERT INTO refresh_token (id, account_id, token_hash, expires_at) VALUES ($1, $2, $3, $4)")
        .bind(Uuid::now_v7())
        .bind(account)
        .bind(sha256_hex(&token))
        .bind(Utc::now() + Duration::days(REFRESH_TTL_DAYS))
        .execute(&mut **tx)
        .await?;
    Ok(token)
}

type RefreshRow = (
    Uuid,
    Uuid,
    Option<chrono::DateTime<Utc>>,
    chrono::DateTime<Utc>,
);

#[derive(Deserialize)]
pub struct RefreshReq {
    pub refresh_token: String,
}

pub async fn refresh(
    State(st): State<AppState>,
    Json(req): Json<RefreshReq>,
) -> AppResult<Json<Value>> {
    let mut tx = st.db.begin().await?;
    let row: Option<RefreshRow> = sqlx::query_as(
        "SELECT id, account_id, revoked_at, expires_at FROM refresh_token WHERE token_hash = $1 FOR UPDATE",
    )
    .bind(sha256_hex(&req.refresh_token))
    .fetch_optional(&mut *tx)
    .await?;
    let (id, account, revoked, expires) = row.ok_or(AppError::Unauthorized)?;
    if revoked.is_some() {
        // Reuse of a rotated token: revoke the whole family for safety.
        sqlx::query("UPDATE refresh_token SET revoked_at = now() WHERE account_id = $1 AND revoked_at IS NULL")
            .bind(account)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Err(AppError::Unauthorized);
    }
    if expires < Utc::now() {
        return Err(AppError::Unauthorized);
    }
    sqlx::query("UPDATE refresh_token SET revoked_at = now() WHERE id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    let token = new_refresh(&mut tx, account).await?;
    tx.commit().await?;
    Ok(Json(
        json!({ "access_token": issue_access(&st.cfg.jwt_secret, account)?, "refresh_token": token, "expires_in": ACCESS_TTL_SECS }),
    ))
}

pub async fn me_json(st: &AppState, account: Uuid) -> AppResult<Value> {
    let (phone, name, avatar): (String, String, Option<Uuid>) =
        sqlx::query_as("SELECT phone, display_name, avatar_media FROM account WHERE id = $1")
            .bind(account)
            .fetch_one(&st.db)
            .await?;
    let profiles: Vec<(Uuid, String, String)> = sqlx::query_as(
        "SELECT id, role, verification_status FROM role_profile WHERE account_id = $1 ORDER BY created_at",
    )
    .bind(account)
    .fetch_all(&st.db)
    .await?;
    // T43: brands this person works for as a teammate appear as extra profiles to switch into.
    let teams: Vec<(Uuid, String, String, String, String)> = sqlx::query_as(
        "SELECT rp.id, rp.role, rp.verification_status, tm.role, COALESCE(o.legal_name, a.display_name)
         FROM team_member tm JOIN role_profile rp ON rp.id = tm.org_profile JOIN account a ON a.id = rp.account_id
         LEFT JOIN organisation o ON o.owner_profile = rp.id WHERE tm.account_id = $1 AND tm.status = 'active' ORDER BY tm.accepted_at",
    )
    .bind(account)
    .fetch_all(&st.db)
    .await?;
    let mut list: Vec<Value> = profiles
        .into_iter()
        .map(|(id, role, v)| json!({"id": id, "role": role, "verification_status": v}))
        .collect();
    list.extend(teams.into_iter().map(|(id, role, v, t, org)| json!({"id": id, "role": role, "verification_status": v, "team_role": t, "org_name": org})));
    Ok(json!({
        "account": { "id": account, "phone": phone, "display_name": name, "avatar_url": crate::routes::media::url(avatar) },
        "profiles": list
    }))
}

pub async fn me(State(st): State<AppState>, a: Authed) -> AppResult<Json<Value>> {
    Ok(Json(me_json(&st, a.account_id).await?))
}

#[derive(Deserialize)]
pub struct AddProfile {
    pub role: String,
}

pub async fn add_profile(
    State(st): State<AppState>,
    a: Authed,
    Json(req): Json<AddProfile>,
) -> AppResult<Json<Value>> {
    let role = req.role.as_str();
    if !["business", "creator", "lead", "participant"].contains(&role) {
        return Err(AppError::Unprocessable(
            "Role must be business, creator, lead or participant.".into(),
        ));
    }
    let id = Uuid::now_v7();
    // Participants need only adult self-confirmation; others go through review (T4).
    sqlx::query("INSERT INTO role_profile (id, account_id, role) VALUES ($1, $2, $3)")
        .bind(id)
        .bind(a.account_id)
        .bind(role)
        .execute(&st.db)
        .await
        .map_err(|e| match AppError::from(e) {
            AppError::Conflict(_) => {
                AppError::Conflict(format!("You already have a {role} profile."))
            }
            o => o,
        })?;
    Ok(Json(
        json!({ "id": id, "role": role, "verification_status": "pending" }),
    ))
}

/// Bootstrap admin for dev and staging. On staging the phone comes from the private ADMIN_PHONE setting.
pub async fn seed_dev(st: &AppState) -> AppResult<()> {
    if !st.cfg.show_otp() {
        return Ok(());
    }
    let Some(phone) = st.cfg.admin_phone.clone() else {
        return Ok(());
    };
    let phone = normalise_phone(&phone)?;
    let phone = phone.as_str();
    let exists: Option<Uuid> = sqlx::query_scalar("SELECT id FROM account WHERE phone = $1")
        .bind(phone)
        .fetch_optional(&st.db)
        .await?;
    if exists.is_none() {
        let id = Uuid::now_v7();
        sqlx::query(
            "INSERT INTO account (id, phone, display_name) VALUES ($1, $2, 'Platform Admin')",
        )
        .bind(id)
        .bind(phone)
        .execute(&st.db)
        .await?;
        sqlx::query("INSERT INTO role_profile (id, account_id, role, verification_status) VALUES ($1, $2, 'admin', 'approved')")
            .bind(Uuid::now_v7())
            .bind(id)
            .execute(&st.db)
            .await?;
    }
    Ok(())
}

/// The active role profile for this request (validates the x-role-profile header).
pub async fn active(ctx: AuthCtx) -> AppResult<Json<Value>> {
    Ok(Json(
        json!({ "account_id": ctx.account_id, "profile_id": ctx.profile_id, "role": ctx.role, "verification_status": ctx.verification }),
    ))
}

#[derive(Deserialize)]
pub struct Rename {
    pub display_name: String,
}

pub async fn rename(
    State(st): State<AppState>,
    a: Authed,
    Json(r): Json<Rename>,
) -> AppResult<Json<Value>> {
    let n = r.display_name.trim();
    if n.len() < 2 || n.len() > 80 {
        return Err(AppError::BadRequest(
            "Name must be 2 to 80 characters.".into(),
        ));
    }
    sqlx::query("UPDATE account SET display_name = $1, updated_at = now() WHERE id = $2")
        .bind(n)
        .bind(a.account_id)
        .execute(&st.db)
        .await?;
    Ok(Json(me_json(&st, a.account_id).await?))
}
