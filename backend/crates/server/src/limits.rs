//! Per-client fixed-window rate limiting and request IDs.
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use axum::{
    extract::{Request, State},
    http::HeaderValue,
    middleware::Next,
    response::{IntoResponse, Response},
};
use dashmap::DashMap;

use crate::{error::AppError, state::AppState};

#[derive(Clone)]
pub struct RateLimiter {
    per_window: u32,
    window: Duration,
    hits: Arc<DashMap<String, (Instant, u32)>>,
}

impl RateLimiter {
    pub fn new(per_window: u32, window: Duration) -> Self {
        Self {
            per_window,
            window,
            hits: Arc::new(DashMap::new()),
        }
    }
    /// Returns remaining requests, or None when the client is over the limit.
    pub fn check(&self, key: &str, now: Instant) -> Option<u32> {
        let mut e = self.hits.entry(key.to_string()).or_insert((now, 0));
        if now.duration_since(e.0) >= self.window {
            *e = (now, 0);
        }
        if e.1 >= self.per_window {
            return None;
        }
        e.1 += 1;
        Some(self.per_window - e.1)
    }
}

fn client_key(req: &Request) -> String {
    req.headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "local".into())
}

pub async fn rate_limit(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let key = client_key(&req);
    match st.limiter.check(&key, Instant::now()) {
        None => {
            let mut r = AppError::RateLimited.into_response();
            r.headers_mut()
                .insert("retry-after", HeaderValue::from_static("60"));
            r
        }
        Some(left) => {
            let mut r = next.run(req).await;
            if let Ok(v) = HeaderValue::from_str(&left.to_string()) {
                r.headers_mut().insert("x-ratelimit-remaining", v);
            }
            r
        }
    }
}

pub async fn request_id(mut req: Request, next: Next) -> Response {
    let id = req
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        .unwrap_or_else(|| uuid::Uuid::now_v7().to_string());
    req.extensions_mut().insert(id.clone());
    let started = Instant::now();
    let mut r = next.run(req).await;
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    if let Ok(v) = HeaderValue::from_str(&format!("app;dur={ms:.2}")) {
        r.headers_mut().insert("server-timing", v);
    }
    if let Ok(v) = HeaderValue::from_str(&id) {
        r.headers_mut().insert("x-request-id", v);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_per_client_and_resets_after_window() {
        let l = RateLimiter::new(3, Duration::from_secs(60));
        let t0 = Instant::now();
        assert_eq!(l.check("a", t0), Some(2));
        assert_eq!(l.check("a", t0), Some(1));
        assert_eq!(l.check("a", t0), Some(0));
        assert_eq!(l.check("a", t0), None);
        assert_eq!(l.check("b", t0), Some(2)); // other clients unaffected
        assert_eq!(l.check("a", t0 + Duration::from_secs(61)), Some(2));
    }
}
