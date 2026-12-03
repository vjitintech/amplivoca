//! T25: results tracking. Each deal can get one tracked link (amplivoca short link that
//! redirects to the brand's page) and one promo code. Clicks are counted without storing
//! anything about the visitor; the brand records orders and revenue from its own store.
use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use rand::Rng;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    audit,
    auth::AuthCtx,
    error::{AppError, AppResult},
    routes::deal_room::load_deal,
    state::AppState,
};

const ALPHA: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";

fn slug() -> String {
    let mut r = rand::thread_rng();
    (0..7)
        .map(|_| ALPHA[r.gen_range(0..ALPHA.len())] as char)
        .collect()
}

/// A readable promo code from the creator's name, e.g. KIRAN-7Q4.
pub fn default_code(name: &str) -> String {
    let base: String = name
        .chars()
        .filter(|c| c.is_ascii_alphabetic())
        .take(8)
        .collect::<String>()
        .to_uppercase();
    let base = if base.len() < 3 {
        "AMPV".to_string()
    } else {
        base
    };
    let mut r = rand::thread_rng();
    let tail: String = (0..3)
        .map(|_| ALPHA[r.gen_range(0..ALPHA.len())] as char)
        .collect::<String>()
        .to_uppercase();
    format!("{base}-{tail}")
}

pub fn valid_code(c: &str) -> bool {
    (4..=20).contains(&c.len()) && c.chars().all(|x| x.is_ascii_alphanumeric() || x == '-')
}

async fn party(st: &AppState, ctx: &AuthCtx, deal: Uuid) -> AppResult<(bool, Uuid)> {
    let d = load_deal(&st.db, deal, false)
        .await
        .map_err(|_| AppError::NotFound)?;
    if d.owner != ctx.profile_id && d.provider != ctx.profile_id {
        return Err(AppError::NotFound);
    }
    Ok((d.owner == ctx.profile_id, d.provider))
}

pub async fn results_json(st: &AppState, deal: Uuid) -> AppResult<Value> {
    let t: Option<(String, String, String, i64, i64)> = sqlx::query_as(
        "SELECT slug, destination_url, promo_code, clicks, filtered FROM deal_tracking WHERE deal_id = $1",
    )
    .bind(deal)
    .fetch_optional(&st.db)
    .await?;
    let (orders, revenue): (i64, i64) =
        sqlx::query_as("SELECT COALESCE(sum(orders),0)::bigint, COALESCE(sum(revenue),0)::bigint FROM deal_sale WHERE deal_id = $1").bind(deal).fetch_one(&st.db).await?;
    let cost: Option<i64> =
        sqlx::query_scalar("SELECT sum(amount)::bigint FROM milestone WHERE deal_id = $1")
            .bind(deal)
            .fetch_one(&st.db)
            .await?;
    let sales: Vec<(Uuid, i32, i64, chrono::NaiveDate, String)> =
        sqlx::query_as("SELECT id, orders, revenue, period_on, note FROM deal_sale WHERE deal_id = $1 ORDER BY period_on DESC, created_at DESC LIMIT 50")
            .bind(deal)
            .fetch_all(&st.db)
            .await?;
    let clicks = t.as_ref().map(|x| x.3).unwrap_or(0);
    let filtered = t.as_ref().map(|x| x.4).unwrap_or(0);
    let per = |n: i64| cost.filter(|_| n > 0).map(|c| c / n);
    let placements = placements_json(st, deal).await?;
    let scans: i64 = placements.iter().filter_map(|p| p["scans"].as_i64()).sum();
    Ok(json!({
        "placements": placements, "qr_scans": scans,
        "tracking": t.map(|(s, d, p, _, _)| json!({ "path": format!("/r/{s}"), "slug": s, "destination_url": d, "promo_code": p })),
        "clicks": clicks, "filtered_clicks": filtered, "orders": orders, "revenue": revenue, "cost": cost,
        "cost_per_click": per(clicks), "cost_per_order": per(orders),
        "return_on_spend": cost.filter(|c| *c > 0).map(|c| (revenue as f64 / c as f64 * 100.0).round() / 100.0),
        "sales": sales.into_iter().map(|(id, o, r, d, n)| json!({ "id": id, "orders": o, "revenue": r, "period_on": d, "note": n })).collect::<Vec<_>>(),
    }))
}

pub async fn get_results(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(deal): Path<Uuid>,
) -> AppResult<Json<Value>> {
    party(&st, &ctx, deal).await?;
    Ok(Json(results_json(&st, deal).await?))
}

#[derive(Deserialize)]
pub struct SetupReq {
    pub destination_url: String,
    pub promo_code: Option<String>,
}

pub async fn setup(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(deal): Path<Uuid>,
    Json(r): Json<SetupReq>,
) -> AppResult<Json<Value>> {
    let (is_owner, provider) = party(&st, &ctx, deal).await?;
    if !is_owner {
        return Err(AppError::Forbidden(
            "Only the brand sets up tracking for this deal.".into(),
        ));
    }
    let url = r.destination_url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://"))
        || url.contains(char::is_whitespace)
        || url.len() > 500
    {
        return Err(AppError::Unprocessable(
            "Destination must be a full link starting with https://".into(),
        ));
    }
    let code = match r
        .promo_code
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
    {
        Some(c) => {
            let c = c.to_uppercase();
            if !valid_code(&c) {
                return Err(AppError::Unprocessable(
                    "Promo code: 4 to 20 letters, numbers or hyphens.".into(),
                ));
            }
            c
        }
        None => {
            let name: String = sqlx::query_scalar("SELECT a.display_name FROM role_profile rp JOIN account a ON a.id = rp.account_id WHERE rp.id = $1")
                .bind(provider)
                .fetch_one(&st.db)
                .await?;
            default_code(&name)
        }
    };
    let mut tx = st.db.begin().await?;
    sqlx::query(
        "INSERT INTO deal_tracking (deal_id, slug, destination_url, promo_code) VALUES ($1,$2,$3,$4)
         ON CONFLICT (deal_id) DO UPDATE SET destination_url = $3, promo_code = $4",
    )
    .bind(deal)
    .bind(slug())
    .bind(url)
    .bind(&code)
    .execute(&mut *tx)
    .await
    .map_err(|e| match AppError::from(e) {
        AppError::Conflict(_) => AppError::Conflict("That promo code is already used by another deal.".into()),
        o => o,
    })?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "tracking.setup",
        &format!("deal:{deal}"),
        json!({ "promo_code": code }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(results_json(&st, deal).await?))
}

#[derive(Deserialize)]
pub struct SaleReq {
    pub orders: i32,
    pub revenue: i64,
    pub period_on: Option<chrono::NaiveDate>,
    #[serde(default)]
    pub note: String,
}

pub async fn record_sale(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(deal): Path<Uuid>,
    Json(r): Json<SaleReq>,
) -> AppResult<Json<Value>> {
    let (is_owner, _) = party(&st, &ctx, deal).await?;
    if !is_owner {
        return Err(AppError::Forbidden(
            "Only the brand records sales for this deal.".into(),
        ));
    }
    if r.orders < 0 || r.revenue < 0 || (r.orders == 0 && r.revenue == 0) {
        return Err(AppError::Unprocessable(
            "Enter the number of orders and/or the revenue.".into(),
        ));
    }
    if r.period_on
        .is_some_and(|d| d > chrono::Utc::now().date_naive())
    {
        return Err(AppError::Unprocessable(
            "The sales date cannot be in the future.".into(),
        ));
    }
    let mut tx = st.db.begin().await?;
    sqlx::query("INSERT INTO deal_sale (id, deal_id, recorded_by, orders, revenue, period_on, note) VALUES ($1,$2,$3,$4,$5,COALESCE($6, current_date),$7)")
        .bind(Uuid::now_v7())
        .bind(deal)
        .bind(ctx.account_id)
        .bind(r.orders)
        .bind(r.revenue)
        .bind(r.period_on)
        .bind(r.note.trim().chars().take(200).collect::<String>())
        .execute(&mut *tx)
        .await?;
    audit::record(
        &mut tx,
        Some(ctx.account_id),
        "tracking.sale",
        &format!("deal:{deal}"),
        json!({ "orders": r.orders, "revenue": r.revenue }),
    )
    .await?;
    tx.commit().await?;
    Ok(Json(results_json(&st, deal).await?))
}

const BOTS: &[&str] = &[
    "bot",
    "crawl",
    "spider",
    "slurp",
    "preview",
    "facebookexternalhit",
    "whatsapp",
    "telegram",
    "slack",
    "discord",
    "curl",
    "wget",
    "python",
    "httpx",
    "go-http",
    "java/",
    "headless",
    "phantom",
    "scrapy",
    "embedly",
    "skype",
];

/// Link previews, crawlers and scripts are not people; they are redirected but not counted.
pub fn is_bot(ua: &str) -> bool {
    let u = ua.to_lowercase();
    u.trim().is_empty() || BOTS.iter().any(|b| u.contains(b))
}

/// Visitor key for de-duplication only: hash of IP + browser with a salt that changes daily,
/// so no raw IP is stored and nothing links across days.
fn visitor(headers: &HeaderMap, secret: &str) -> String {
    let ip = headers
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .unwrap_or("unknown")
        .trim()
        .to_string();
    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let day = chrono::Utc::now().date_naive();
    hex::encode(Sha256::digest(
        format!("{secret}|{day}|{ip}|{ua}").as_bytes(),
    ))
}

/// Public short link: counts real, unique clicks (one per visitor per 30 minutes) and redirects.
pub async fn follow(
    State(st): State<AppState>,
    Path(s): Path<String>,
    headers: HeaderMap,
) -> Response {
    // T41: a slug is either the deal's main link or one of its offline QR placements.
    let row: Result<Option<(Uuid, String, Option<Uuid>)>, _> = sqlx::query_as(
        "SELECT deal_id, destination_url, NULL::uuid FROM deal_tracking WHERE slug = $1
         UNION ALL
         SELECT p.deal_id, t.destination_url, p.id FROM tracking_placement p JOIN deal_tracking t ON t.deal_id = p.deal_id WHERE p.slug = $1
         LIMIT 1",
    )
    .bind(&s)
    .fetch_optional(&st.db)
    .await;
    let (deal, url, placement) = match row {
        Ok(Some(r)) => r,
        Ok(None) => return (StatusCode::NOT_FOUND, "This link is not active.").into_response(),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let ua = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let counted = if is_bot(ua) {
        false
    } else {
        let v = visitor(&headers, &st.cfg.otp_pepper);
        let seen: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM deal_click WHERE deal_id = $1 AND visitor = $2 AND at > now() - interval '30 minutes')",
        )
        .bind(deal)
        .bind(&v)
        .fetch_one(&st.db)
        .await
        .unwrap_or(true);
        if !seen {
            let _ = sqlx::query("INSERT INTO deal_click (deal_id, visitor) VALUES ($1,$2)")
                .bind(deal)
                .bind(&v)
                .execute(&st.db)
                .await;
        }
        !seen
    };
    let (q, id) = match (placement, counted) {
        (Some(p), true) => (
            "UPDATE tracking_placement SET scans = scans + 1 WHERE id = $1",
            p,
        ),
        (Some(p), false) => (
            "UPDATE tracking_placement SET filtered = filtered + 1 WHERE id = $1",
            p,
        ),
        (None, true) => (
            "UPDATE deal_tracking SET clicks = clicks + 1 WHERE deal_id = $1",
            deal,
        ),
        (None, false) => (
            "UPDATE deal_tracking SET filtered = filtered + 1 WHERE deal_id = $1",
            deal,
        ),
    };
    let _ = sqlx::query(q).bind(id).execute(&st.db).await;
    let url = if placement.is_some() {
        with_qr_tag(&url)
    } else {
        url
    };
    (
        StatusCode::FOUND,
        [
            (header::LOCATION, url),
            (header::CACHE_CONTROL, "no-store".into()),
        ],
    )
        .into_response()
}

/// Tag offline scans so the brand's own analytics can tell them apart.
pub fn with_qr_tag(url: &str) -> String {
    let (base, frag) = match url.split_once('#') {
        Some((b, f)) => (b, format!("#{f}")),
        None => (url, String::new()),
    };
    let sep = if base.contains('?') { '&' } else { '?' };
    format!("{base}{sep}utm_source=amplivoca&utm_medium=qr{frag}")
}

pub async fn placements_json(st: &AppState, deal: Uuid) -> AppResult<Vec<Value>> {
    let rows: Vec<(Uuid, String, String, i64, i64)> =
        sqlx::query_as("SELECT id, label, slug, scans, filtered FROM tracking_placement WHERE deal_id = $1 ORDER BY created_at")
            .bind(deal)
            .fetch_all(&st.db)
            .await?;
    Ok(rows
        .into_iter()
        .map(|(id, l, s, n, f)| json!({ "id": id, "label": l, "slug": s, "path": format!("/r/{s}"), "scans": n, "filtered": f }))
        .collect())
}

#[derive(Deserialize)]
pub struct PlacementReq {
    pub label: String,
}

/// POST /deals/{id}/placements — the brand adds an offline QR placement (e.g. "Store counter, Ameerpet").
pub async fn add_placement(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(deal): Path<Uuid>,
    Json(r): Json<PlacementReq>,
) -> AppResult<Json<Value>> {
    let (is_owner, _) = party(&st, &ctx, deal).await?;
    if !is_owner {
        return Err(AppError::Forbidden(
            "Only the brand adds QR placements.".into(),
        ));
    }
    let has: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM deal_tracking WHERE deal_id = $1)")
            .bind(deal)
            .fetch_one(&st.db)
            .await?;
    if !has {
        return Err(AppError::Conflict("Create the tracked link first.".into()));
    }
    let label = r.label.trim();
    if !(2..=60).contains(&label.chars().count()) {
        return Err(AppError::Unprocessable(
            "Name where the QR code will be (2–60 characters).".into(),
        ));
    }
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM tracking_placement WHERE deal_id = $1")
        .bind(deal)
        .fetch_one(&st.db)
        .await?;
    if n >= 20 {
        return Err(AppError::Conflict(
            "Up to 20 QR placements per deal.".into(),
        ));
    }
    sqlx::query("INSERT INTO tracking_placement (id, deal_id, slug, label) VALUES ($1,$2,$3,$4)")
        .bind(Uuid::now_v7())
        .bind(deal)
        .bind(slug())
        .bind(label)
        .execute(&st.db)
        .await
        .map_err(|e| match AppError::from(e) {
            AppError::Conflict(_) => {
                AppError::Conflict("You already have a placement with that name.".into())
            }
            o => o,
        })?;
    Ok(Json(results_json(&st, deal).await?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn qr_scans_are_tagged() {
        assert_eq!(
            with_qr_tag("https://x.in/p"),
            "https://x.in/p?utm_source=amplivoca&utm_medium=qr"
        );
        assert_eq!(
            with_qr_tag("https://x.in/p?a=1#top"),
            "https://x.in/p?a=1&utm_source=amplivoca&utm_medium=qr#top"
        );
    }
    #[test]
    fn bots_and_previews_are_not_people() {
        assert!(
            is_bot("facebookexternalhit/1.1")
                && is_bot("WhatsApp/2.23")
                && is_bot("python-httpx/0.27")
                && is_bot("")
        );
        assert!(!is_bot("Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 Mobile/15E148"));
    }

    #[test]
    fn codes_from_names() {
        let c = default_code("Kiran Varma");
        assert!(c.starts_with("KIRANVAR-") && valid_code(&c), "{c}");
        assert!(default_code("Jo").starts_with("AMPV-"));
        assert!(!valid_code("ab") && !valid_code("SALE 10") && valid_code("SALE-10"));
    }
}
