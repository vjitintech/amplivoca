use sqlx::PgPool;
use std::sync::Arc;

use crate::realtime::Hub;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub cfg: Arc<Config>,
    pub hub: Hub,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub env: String,
    pub jwt_secret: String,
    pub otp_pepper: String,
    pub webhook_secret: String,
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
        }
    }
    pub fn is_dev(&self) -> bool {
        self.env == "dev"
    }
}
