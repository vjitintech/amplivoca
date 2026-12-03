//! T39: public creator portfolio (opt-in share link) and indicative rate guidance.
use axum::{
    extract::{Path, Query, State},
    Json,
};
use domain::rates;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::AuthCtx,
    error::{AppError, AppResult},
    state::AppState,
};

/// Largest single-platform audience (bands are never summed across platforms).
async fn top_social(st: &AppState, profile: Uuid) -> AppResult<Option<(String, i64)>> {
    Ok(sqlx::query_as("SELECT platform, followers FROM social_account WHERE profile_id = $1 ORDER BY followers DESC LIMIT 1")
        .bind(profile)
        .fetch_optional(&st.db)
        .await?)
}

#[derive(Deserialize)]
pub struct SuggestQ {
    pub profile: Option<Uuid>,
}

/// GET /rates/suggest?profile= — indicative ranges for a creator (yourself if no profile is given).
pub async fn suggest(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Query(q): Query<SuggestQ>,
) -> AppResult<Json<Value>> {
    let profile = q.profile.unwrap_or(ctx.profile_id);
    let c: Option<(Option<f64>, Vec<String>, Option<i64>, Option<i64>)> =
        sqlx::query_as("SELECT engagement_rate::float8, formats, rate_min, rate_max FROM creator_profile WHERE profile_id = $1")
            .bind(profile)
            .fetch_optional(&st.db)
            .await?;
    let (er, formats, rmin, rmax) = c.ok_or(AppError::NotFound)?;
    let Some((platform, followers)) = top_social(&st, profile).await? else {
        return Ok(Json(
            json!({ "profile_id": profile, "band": null, "ranges": [], "note": "Add a social account to see suggested rates." }),
        ));
    };
    let band = shared_kernel::follower_band(followers);
    let ranges = rates::suggest(band, er, &formats);
    // On-platform evidence: agreed totals of completed creator deals with creators in the same band.
    let deals: Vec<(i64, i64)> = sqlx::query_as(
        "SELECT (SELECT sum(amount) FROM milestone m WHERE m.deal_id = d.id)::bigint,
                COALESCE((SELECT max(followers) FROM social_account s WHERE s.profile_id = d.provider_profile), 0)
         FROM deal d WHERE d.division = 'a' AND d.status = 'completed' ORDER BY d.created_at DESC LIMIT 500",
    )
    .fetch_all(&st.db)
    .await?;
    let same: Vec<i64> = deals
        .into_iter()
        .filter(|(_, f)| shared_kernel::follower_band(*f) == band)
        .map(|(a, _)| a)
        .collect();
    let count = same.len();
    let median = rates::median(same, 5);
    let ask = match (rmin, rmax) {
        (Some(a), Some(b)) => Some((a + b) / 2),
        (Some(a), None) | (None, Some(a)) => Some(a),
        _ => None,
    };
    let reel = ranges
        .iter()
        .find(|r| r.format == "reel")
        .or(ranges.first())
        .cloned();
    Ok(Json(json!({
        "profile_id": profile, "band": band, "platform": platform, "followers": followers, "engagement_rate": er,
        "ranges": ranges,
        "your_rate": ask.zip(reel).map(|(a, r)| json!({ "midpoint": a, "position": rates::position(a, &r), "format": r.format })),
        "on_platform": { "completed_deals": count, "median_deal": median },
        "note": "Indicative ranges for India by audience size, adjusted for engagement and format. Real prices vary with niche, usage rights and timing.",
    })))
}

#[derive(Deserialize)]
pub struct ShareReq {
    pub enabled: bool,
    pub slug: Option<String>,
}

fn slugify(name: &str) -> String {
    let s: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let s = s
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let s: String = s.chars().take(24).collect();
    if s.len() < 3 {
        format!("creator-{s}")
    } else {
        s
    }
}

pub fn valid_slug(s: &str) -> bool {
    let b = s.as_bytes();
    (3..=30).contains(&b.len())
        && b[0].is_ascii_alphanumeric()
        && b.iter()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// PUT /creators/me/share — turn the public portfolio link on or off and pick its address.
pub async fn set_share(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Json(r): Json<ShareReq>,
) -> AppResult<Json<Value>> {
    ctx.require(&["creator"])?;
    let current: Option<Option<String>> =
        sqlx::query_scalar("SELECT share_slug FROM creator_profile WHERE profile_id = $1")
            .bind(ctx.profile_id)
            .fetch_optional(&st.db)
            .await?;
    let current =
        current.ok_or_else(|| AppError::Conflict("Save your creator profile first.".into()))?;
    let slug = match r
        .slug
        .as_deref()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
    {
        Some(s) if !valid_slug(&s) => {
            return Err(AppError::Unprocessable(
                "Link name: 3–30 lowercase letters, numbers or dashes.".into(),
            ))
        }
        Some(s) => s,
        None => match current {
            Some(s) => s,
            None => {
                let name: String = sqlx::query_scalar("SELECT a.display_name FROM role_profile rp JOIN account a ON a.id = rp.account_id WHERE rp.id = $1")
                    .bind(ctx.profile_id)
                    .fetch_one(&st.db)
                    .await?;
                format!(
                    "{}-{}",
                    slugify(&name),
                    &Uuid::now_v7().simple().to_string()[26..]
                )
            }
        },
    };
    sqlx::query(
        "UPDATE creator_profile SET share_enabled = $2, share_slug = $3 WHERE profile_id = $1",
    )
    .bind(ctx.profile_id)
    .bind(r.enabled)
    .bind(&slug)
    .execute(&st.db)
    .await
    .map_err(|e| match AppError::from(e) {
        AppError::Conflict(_) => AppError::Conflict("That link name is taken. Try another.".into()),
        o => o,
    })?;
    Ok(Json(
        json!({ "enabled": r.enabled, "slug": slug, "path": format!("/p/{slug}") }),
    ))
}

/// GET /creators/me/posts — the creator's live posts, for choosing what to feature.
pub async fn my_posts(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    ctx.require(&["creator"])?;
    let share: Option<(Option<String>, bool)> = sqlx::query_as(
        "SELECT share_slug, share_enabled FROM creator_profile WHERE profile_id = $1",
    )
    .bind(ctx.profile_id)
    .fetch_optional(&st.db)
    .await?;
    let rows: Vec<(Uuid, String, chrono::NaiveDate, String, bool, String)> = sqlx::query_as(
        "SELECT lp.id, lp.url, lp.posted_on, lp.status, lp.featured, COALESCE(o.legal_name, 'a brand')
         FROM live_post lp JOIN deal d ON d.id = lp.deal_id LEFT JOIN organisation o ON o.owner_profile = d.owner_profile
         WHERE d.provider_profile = $1 ORDER BY lp.posted_on DESC",
    )
    .bind(ctx.profile_id)
    .fetch_all(&st.db)
    .await?;
    let (slug, enabled) = share.unwrap_or((None, false));
    Ok(Json(json!({
        "share": { "slug": slug, "enabled": enabled, "path": slug.as_ref().map(|s| format!("/p/{s}")) },
        "items": rows.into_iter().map(|(id, u, on, s, f, b)| json!({ "id": id, "url": u, "posted_on": on, "status": s, "featured": f, "brand": b })).collect::<Vec<_>>(),
    })))
}

#[derive(Deserialize)]
pub struct FeatureReq {
    pub post_ids: Vec<Uuid>,
}

/// PUT /creators/me/featured — up to 6 of your own live posts (not ones taken down early).
pub async fn set_featured(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Json(r): Json<FeatureReq>,
) -> AppResult<Json<Value>> {
    ctx.require(&["creator"])?;
    if r.post_ids.len() > 6 {
        return Err(AppError::Unprocessable("Feature up to 6 posts.".into()));
    }
    let mut tx = st.db.begin().await?;
    let ok: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM live_post lp JOIN deal d ON d.id = lp.deal_id WHERE lp.id = ANY($1) AND d.provider_profile = $2 AND lp.status <> 'taken_down'",
    )
    .bind(&r.post_ids)
    .bind(ctx.profile_id)
    .fetch_one(&mut *tx)
    .await?;
    if ok as usize != r.post_ids.len() {
        return Err(AppError::Unprocessable(
            "You can only feature your own posts that are still up.".into(),
        ));
    }
    sqlx::query("UPDATE live_post lp SET featured = (lp.id = ANY($1)) FROM deal d WHERE d.id = lp.deal_id AND d.provider_profile = $2")
        .bind(&r.post_ids)
        .bind(ctx.profile_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    my_posts(State(st), ctx).await
}

/// GET /public/creators/{slug} — no sign-in. Only what the creator chose to share; never contact details.
pub async fn public(
    State(st): State<AppState>,
    Path(slug): Path<String>,
) -> AppResult<Json<Value>> {
    let row: Option<(Uuid, String, Option<Uuid>, String, Vec<String>, Vec<String>, Option<String>, Option<String>, Vec<String>, String)> = sqlx::query_as(
        "SELECT c.profile_id, a.display_name, a.avatar_media, c.bio, c.tags, c.languages, c.city, c.state, c.formats, rp.verification_status
         FROM creator_profile c JOIN role_profile rp ON rp.id = c.profile_id JOIN account a ON a.id = rp.account_id
         WHERE c.share_slug = $1 AND c.share_enabled AND rp.verification_status <> 'suspended'",
    )
    .bind(&slug)
    .fetch_optional(&st.db)
    .await?;
    let (profile, name, avatar, bio, tags, langs, city, state, formats, vstatus) =
        row.ok_or(AppError::NotFound)?;
    let socials: Vec<(String, String, String, i64, String)> = sqlx::query_as(
        "SELECT platform, handle, url, followers, ownership FROM social_account WHERE profile_id = $1 ORDER BY followers DESC",
    )
    .bind(profile)
    .fetch_all(&st.db)
    .await?;
    let posts: Vec<(String, chrono::NaiveDate, String, String)> = sqlx::query_as(
        "SELECT lp.url, lp.posted_on, lp.status, COALESCE(o.legal_name, 'a brand') FROM live_post lp JOIN deal d ON d.id = lp.deal_id
         LEFT JOIN organisation o ON o.owner_profile = d.owner_profile
         WHERE d.provider_profile = $1 AND lp.featured AND lp.status <> 'taken_down' ORDER BY lp.posted_on DESC LIMIT 6",
    )
    .bind(profile)
    .fetch_all(&st.db)
    .await?;
    let (rating, ratings, completed): (Option<f64>, i64, i64) = sqlx::query_as(
        "SELECT (SELECT avg(score)::float8 FROM rating WHERE ratee = $1), (SELECT count(*) FROM rating WHERE ratee = $1),
                (SELECT count(*) FROM deal WHERE provider_profile = $1 AND status = 'completed')",
    )
    .bind(profile)
    .fetch_one(&st.db)
    .await?;
    let trust = crate::routes::trust::trust_json(&st, profile).await?;
    Ok(Json(json!({
        "slug": slug, "display_name": name, "avatar_url": crate::routes::media::url(avatar), "bio": bio, "tags": tags, "languages": langs,
        "city": city, "state": state, "formats": formats, "verified": vstatus == "approved",
        "socials": socials.into_iter().map(|(p, h, u, f, own)| json!({ "platform": p, "handle": h, "url": u, "followers": f,
            "band": shared_kernel::follower_band(f), "owner_verified": own == "verified" })).collect::<Vec<_>>(),
        "featured": posts.into_iter().map(|(u, on, s, b)| json!({ "url": u, "posted_on": on, "kept_up": s == "kept_up", "brand": b })).collect::<Vec<_>>(),
        "rating": { "average": rating.map(|r| (r * 10.0).round() / 10.0), "count": ratings }, "completed_deals": completed,
        "trust": { "score": trust["score"], "level": trust["level"] },
    })))
}
