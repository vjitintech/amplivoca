use sqlx::PgPool;
use std::sync::Arc;

use crate::{limits::RateLimiter, realtime::Hub};

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub cfg: Arc<Config>,
    pub hub: Hub,
    pub limiter: RateLimiter,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub env: String,
    pub jwt_secret: String,
    pub otp_pepper: String,
    pub webhook_secret: String,
    pub rate_per_min: u32,
    /// Browser origins allowed to call the API (comma-separated in ALLOWED_ORIGINS).
    pub allowed_origins: Vec<String>,
    /// Phone number of the bootstrap admin (dev/staging only). Keep it private on staging.
    pub admin_phone: Option<String>,
    pub db_max_connections: u32,
}

impl Config {
    pub fn from_env() -> Self {
        Config {
            env: std::env::var("APP_ENV").unwrap_or_else(|_| "dev".into()),
            jwt_secret: std::env::var("JWT_SECRET")
                .unwrap_or_else(|_| "dev-secret-change-me".into()),
            otp_pepper: std::env::var("OTP_PEPPER").unwrap_or_else(|_| "dev-pepper".into()),
            webhook_secret: std::env::var("WEBHOOK_SECRET")
                .unwrap_or_else(|_| "dev-webhook".into()),
            rate_per_min: std::env::var("RATE_LIMIT_PER_MIN")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(600),
            allowed_origins: std::env::var("ALLOWED_ORIGINS")
                .unwrap_or_else(|_| "http://localhost:3000,http://127.0.0.1:3000".into())
                .split(',')
                .map(|s| s.trim().trim_end_matches('/').to_string())
                .filter(|s| !s.is_empty())
                .collect(),
            admin_phone: std::env::var("ADMIN_PHONE")
                .ok()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| {
                    (std::env::var("APP_ENV").unwrap_or_else(|_| "dev".into()) == "dev")
                        .then(|| "+910000000001".to_string())
                }),
            db_max_connections: std::env::var("DB_MAX_CONNECTIONS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(20),
        }
    }
    /// Local development only.
    pub fn is_dev(&self) -> bool {
        self.env == "dev"
    }
    /// Sign-in codes are shown on screen (no SMS) in dev and staging; never in production.
    pub fn show_otp(&self) -> bool {
        matches!(self.env.as_str(), "dev" | "staging")
    }
    /// Outside local dev, refuse to start with the built-in development secrets.
    pub fn validate(&self) -> Result<(), String> {
        if self.is_dev() {
            return Ok(());
        }
        if !matches!(self.env.as_str(), "staging" | "prod") {
            return Err(format!(
                "APP_ENV must be dev, staging or prod (got {})",
                self.env
            ));
        }
        for (name, value, default) in [
            ("JWT_SECRET", &self.jwt_secret, "dev-secret-change-me"),
            ("OTP_PEPPER", &self.otp_pepper, "dev-pepper"),
            ("WEBHOOK_SECRET", &self.webhook_secret, "dev-webhook"),
        ] {
            if value == default || value.len() < 24 {
                return Err(format!(
                    "{name} must be set to a strong secret (24+ characters) when APP_ENV={}",
                    self.env
                ));
            }
        }
        if self
            .allowed_origins
            .iter()
            .any(|o| o.contains("localhost") || o.contains("127.0.0.1"))
            && self.env == "prod"
        {
            return Err("ALLOWED_ORIGINS must not include localhost in production".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Config;

    fn cfg(env: &str, secret: &str) -> Config {
        Config {
            env: env.into(),
            jwt_secret: secret.into(),
            otp_pepper: secret.into(),
            webhook_secret: secret.into(),
            rate_per_min: 600,
            allowed_origins: vec!["https://staging.amplivoca.com".into()],
            admin_phone: None,
            db_max_connections: 5,
        }
    }

    #[test]
    fn staging_needs_strong_secrets_and_shows_codes() {
        assert!(cfg("staging", "dev-secret-change-me").validate().is_err());
        let ok = cfg("staging", "a-very-long-random-staging-secret-123");
        assert!(ok.validate().is_ok() && ok.show_otp() && !ok.is_dev());
        assert!(!cfg("prod", "a-very-long-random-production-secret-1").show_otp());
        assert!(cfg("qa", "a-very-long-random-production-secret-1")
            .validate()
            .is_err());
    }
}
