//! Authentication: JWT access tokens + role-profile context extractor.
use axum::{extract::FromRequestParts, http::request::Parts};
use chrono::Utc;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{error::AppError, state::AppState};

pub const ACCESS_TTL_SECS: i64 = 15 * 60;
pub const REFRESH_TTL_DAYS: i64 = 30;

#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    pub sub: Uuid,
    pub iat: i64,
    pub exp: i64,
}

pub fn issue_access(secret: &str, account: Uuid) -> Result<String, AppError> {
    let now = Utc::now().timestamp();
    let c = Claims {
        sub: account,
        iat: now,
        exp: now + ACCESS_TTL_SECS,
    };
    encode(
        &Header::default(),
        &c,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(e.to_string()))
}

pub fn sha256_hex(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

/// An authenticated account (no role required).
#[derive(Debug, Clone)]
pub struct Authed {
    pub account_id: Uuid,
}

/// An authenticated account acting as one of its role profiles (header `x-role-profile`).
#[derive(Debug, Clone)]
pub struct AuthCtx {
    pub account_id: Uuid,
    pub profile_id: Uuid,
    pub role: String,
    pub verification: String,
    /// T43: set when acting for a brand as a teammate (admin, manager or viewer); `None` for the owner.
    pub team_role: Option<String>,
}

/// What a teammate may do. Viewers only read; managers run campaigns and deals but cannot move money,
/// change the organisation or manage the team. Admins can do everything the owner can.
pub fn team_allows(team_role: &str, method: &axum::http::Method, path: &str) -> bool {
    let read = matches!(
        *method,
        axum::http::Method::GET | axum::http::Method::HEAD | axum::http::Method::OPTIONS
    );
    let inbox = path.contains("/notifications");
    match team_role {
        "admin" => true,
        "viewer" => read || inbox,
        "manager" => {
            read || inbox
                || !(path.ends_with("/fund")
                    || path.ends_with("/approve")
                    || path.ends_with("/fund-incentives")
                    || path.contains("/wallet")
                    || path.contains("/team")
                    || path.contains("/organisations")
                    || path.contains("/media/logo"))
        }
        _ => false,
    }
}

impl AuthCtx {
    pub fn require(&self, roles: &[&str]) -> Result<(), AppError> {
        if roles.contains(&self.role.as_str()) {
            Ok(())
        } else {
            Err(AppError::Forbidden(format!(
                "This action needs one of these roles: {}.",
                roles.join(", ")
            )))
        }
    }
    pub fn require_approved(&self) -> Result<(), AppError> {
        if self.verification == "approved" {
            Ok(())
        } else {
            Err(AppError::Forbidden(
                "Your profile must be verified before you can do this.".into(),
            ))
        }
    }
}

fn bearer(parts: &Parts) -> Option<&str> {
    parts
        .headers
        .get("authorization")?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

impl FromRequestParts<AppState> for Authed {
    type Rejection = AppError;
    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, Self::Rejection> {
        let token = bearer(parts).ok_or(AppError::Unauthorized)?;
        let data = decode::<Claims>(
            token,
            &DecodingKey::from_secret(st.cfg.jwt_secret.as_bytes()),
            &Validation::default(),
        )
        .map_err(|_| AppError::Unauthorized)?;
        let status: Option<String> = sqlx::query_scalar("SELECT status FROM account WHERE id = $1")
            .bind(data.claims.sub)
            .fetch_optional(&st.db)
            .await?;
        match status.as_deref() {
            Some("active") => Ok(Authed {
                account_id: data.claims.sub,
            }),
            Some(_) => Err(AppError::Forbidden("This account is suspended.".into())),
            None => Err(AppError::Unauthorized),
        }
    }
}

impl FromRequestParts<AppState> for AuthCtx {
    type Rejection = AppError;
    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, Self::Rejection> {
        let a = Authed::from_request_parts(parts, st).await?;
        let pid = parts
            .headers
            .get("x-role-profile")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| Uuid::parse_str(v).ok())
            .ok_or_else(|| {
                AppError::BadRequest("Choose an active role (x-role-profile header).".into())
            })?;
        // Your own profile, or a brand you are an active teammate of.
        let row: Option<(String, String, Option<String>)> = sqlx::query_as(
            "SELECT rp.role, rp.verification_status,
                    CASE WHEN rp.account_id = $2 THEN NULL ELSE
                      (SELECT tm.role FROM team_member tm WHERE tm.org_profile = rp.id AND tm.account_id = $2 AND tm.status = 'active') END
             FROM role_profile rp WHERE rp.id = $1 AND (rp.account_id = $2 OR EXISTS
               (SELECT 1 FROM team_member tm WHERE tm.org_profile = rp.id AND tm.account_id = $2 AND tm.status = 'active'))",
        )
        .bind(pid)
        .bind(a.account_id)
        .fetch_optional(&st.db)
        .await?;
        let (role, verification, team_role) = row.ok_or_else(|| {
            AppError::Forbidden("That role profile does not belong to you.".into())
        })?;
        if let Some(t) = &team_role {
            if !team_allows(t, &parts.method, parts.uri.path()) {
                return Err(AppError::Forbidden(format!(
                    "Your team role ({t}) can't do this. Ask the brand's owner or an admin."
                )));
            }
        }
        if verification == "suspended" {
            return Err(AppError::Forbidden("This profile is suspended.".into()));
        }
        Ok(AuthCtx {
            account_id: a.account_id,
            profile_id: pid,
            role,
            verification,
            team_role,
        })
    }
}

#[cfg(test)]
mod team_tests {
    use super::team_allows;
    use axum::http::Method;

    #[test]
    fn team_roles() {
        assert!(team_allows("viewer", &Method::GET, "/deals/x"));
        assert!(!team_allows("viewer", &Method::POST, "/deals/x/offers"));
        assert!(team_allows(
            "viewer",
            &Method::POST,
            "/notifications/read-all"
        ));
        assert!(team_allows("manager", &Method::POST, "/deals/x/offers"));
        assert!(team_allows("manager", &Method::POST, "/drafts/x/review"));
        assert!(!team_allows("manager", &Method::POST, "/milestones/x/fund"));
        assert!(!team_allows(
            "manager",
            &Method::POST,
            "/milestones/x/approve"
        ));
        assert!(!team_allows("manager", &Method::POST, "/wallet/top-up"));
        assert!(!team_allows("manager", &Method::POST, "/team/invites"));
        assert!(team_allows("admin", &Method::POST, "/milestones/x/fund"));
        assert!(!team_allows("owner?", &Method::GET, "/x"));
    }
}
