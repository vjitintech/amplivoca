use axum::{
    extract::{Path, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::{AuthCtx, Authed},
    error::{AppError, AppResult},
    state::AppState,
};

pub const PLATFORMS: &[&str] = &[
    "instagram",
    "youtube",
    "linkedin",
    "x",
    "facebook",
    "threads",
    "snapchat",
    "sharechat",
    "moj",
    "josh",
    "pinterest",
    "telegram",
    "whatsapp_channel",
    "podcast",
    "blog",
    "twitch",
    "reddit",
    "other",
];
pub const BRAND_LINKS: &[&str] = &[
    "website",
    "linkedin",
    "instagram",
    "facebook",
    "x",
    "youtube",
    "google_business",
    "crunchbase",
    "tracxn",
    "indiamart",
    "justdial",
    "other",
];
const FORMATS: &[&str] = &[
    "reel",
    "short",
    "long_video",
    "post",
    "story",
    "live",
    "article",
    "podcast",
];

#[derive(Deserialize)]
pub struct CreatorUpdate {
    pub bio: String,
    pub tags: Vec<String>,
    #[serde(default)]
    pub languages: Vec<String>,
    pub city: Option<String>,
    pub state: Option<String>,
    #[serde(default)]
    pub formats: Vec<String>,
    pub rate_min: Option<i64>,
    pub rate_max: Option<i64>,
    #[serde(default = "yes")]
    pub available: bool,
    pub engagement_rate: Option<f64>,
}
fn yes() -> bool {
    true
}

fn clean_list(v: Vec<String>, max: usize) -> Vec<String> {
    let mut out: Vec<String> = v
        .into_iter()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty() && s.len() <= 40)
        .collect();
    out.sort();
    out.dedup();
    out.truncate(max);
    out
}

pub async fn put_creator(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Json(r): Json<CreatorUpdate>,
) -> AppResult<Json<Value>> {
    ctx.require(&["creator"])?;
    let kw = domain::keywords::normalise(&r.tags);
    let kw_problems = domain::keywords::problems(&kw, 0);
    if !kw_problems.is_empty() {
        return Err(AppError::Unprocessable(kw_problems.join(" ")));
    }
    if r.bio.trim().len() > 1200 {
        return Err(AppError::Unprocessable(
            "Bio must be 1,200 characters or fewer.".into(),
        ));
    }
    if let (Some(a), Some(b)) = (r.rate_min, r.rate_max) {
        if a < 0 || b < a {
            return Err(AppError::Unprocessable(
                "Rate range is invalid: minimum must be ≥ 0 and ≤ maximum.".into(),
            ));
        }
    }
    if let Some(e) = r.engagement_rate {
        if !(0.0..=100.0).contains(&e) {
            return Err(AppError::Unprocessable(
                "Engagement rate must be between 0 and 100%.".into(),
            ));
        }
    }
    let formats = clean_list(r.formats, 8);
    if let Some(bad) = formats.iter().find(|f| !FORMATS.contains(&f.as_str())) {
        return Err(AppError::Unprocessable(format!("Unknown format: {bad}.")));
    }
    sqlx::query(
        "INSERT INTO creator_profile (profile_id, bio, tags, languages, city, state, formats, rate_min, rate_max, available, engagement_rate)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11::numeric)
         ON CONFLICT (profile_id) DO UPDATE SET bio=$2, tags=$3, languages=$4, city=$5, state=$6, formats=$7,
           rate_min=$8, rate_max=$9, available=$10, engagement_rate=$11::numeric",
    )
    .bind(ctx.profile_id)
    .bind(r.bio.trim())
    .bind(&kw)
    .bind(clean_list(r.languages, 8))
    .bind(r.city.map(|c| c.trim().to_string()).filter(|c| !c.is_empty()))
    .bind(r.state.map(|c| c.trim().to_string()).filter(|c| !c.is_empty()))
    .bind(formats)
    .bind(r.rate_min)
    .bind(r.rate_max)
    .bind(r.available)
    .bind(r.engagement_rate.map(|e| format!("{e:.2}")))
    .execute(&st.db)
    .await?;
    creator_json(&st, ctx.profile_id).await.map(Json)
}

pub async fn creator_json(st: &AppState, profile: Uuid) -> AppResult<Value> {
    let row: Option<(String, String, Vec<String>, Vec<String>, Option<String>, Option<String>, Vec<String>, Option<i64>, Option<i64>, bool, Option<f64>, String, Option<Uuid>)> =
        sqlx::query_as(
            "SELECT a.display_name, c.bio, c.tags, c.languages, c.city, c.state, c.formats, c.rate_min, c.rate_max, c.available,
                    c.engagement_rate::float8, rp.verification_status, a.avatar_media
             FROM creator_profile c JOIN role_profile rp ON rp.id = c.profile_id JOIN account a ON a.id = rp.account_id
             WHERE c.profile_id = $1",
        )
        .bind(profile)
        .fetch_optional(&st.db)
        .await?;
    let Some((
        name,
        bio,
        tags,
        languages,
        city,
        state,
        formats,
        rmin,
        rmax,
        available,
        er,
        vstatus,
        avatar,
    )) = row
    else {
        return Err(AppError::NotFound);
    };
    #[allow(clippy::type_complexity)]
    let socials: Vec<(Uuid, String, String, String, i64, String, String, chrono::DateTime<chrono::Utc>, String, Option<chrono::DateTime<chrono::Utc>>)> = sqlx::query_as(
        "SELECT id, platform, handle, url, followers, band, provenance, checked_at, ownership, ownership_at FROM social_account WHERE profile_id = $1 ORDER BY followers DESC",
    )
    .bind(profile)
    .fetch_all(&st.db)
    .await?;
    let rating: (Option<f64>, i64) =
        sqlx::query_as("SELECT avg(score)::float8, count(*) FROM rating WHERE ratee = $1")
            .bind(profile)
            .fetch_one(&st.db)
            .await?;
    Ok(json!({
        "profile_id": profile, "display_name": name, "avatar_url": crate::routes::media::url(avatar), "bio": bio, "tags": tags, "languages": languages, "city": city, "state": state,
        "formats": formats, "rate_min": rmin, "rate_max": rmax, "available": available, "engagement_rate": er,
        "verification_status": vstatus,
        "rating": { "average": rating.0, "count": rating.1 },
        "trust": crate::routes::trust::trust_json(st, profile).await?,
        "socials": socials.into_iter().map(|(id, p, h, u, f, b, pr, c, own, own_at)| json!({
            "id": id, "platform": p, "handle": h, "url": u, "followers": f, "band": b, "provenance": pr, "checked_at": c,
            "ownership": own, "ownership_at": own_at
        })).collect::<Vec<_>>()
    }))
}

pub async fn get_my_creator(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    ctx.require(&["creator"])?;
    match creator_json(&st, ctx.profile_id).await {
        Err(AppError::NotFound) => Ok(Json(
            json!({ "profile_id": ctx.profile_id, "exists": false }),
        )),
        other => other.map(Json),
    }
}

pub async fn get_creator(
    State(st): State<AppState>,
    _a: Authed,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    creator_json(&st, id).await.map(Json)
}

#[derive(Deserialize)]
pub struct SocialAdd {
    pub platform: String,
    pub handle: String,
    pub url: String,
    pub followers: i64,
}

pub async fn add_social(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Json(r): Json<SocialAdd>,
) -> AppResult<Json<Value>> {
    ctx.require(&["creator"])?;
    let platform = r.platform.to_lowercase();
    if !PLATFORMS.contains(&platform.as_str()) {
        return Err(AppError::Unprocessable("Unsupported platform.".into()));
    }
    if r.followers < 0 {
        return Err(AppError::Unprocessable(
            "Followers cannot be negative.".into(),
        ));
    }
    if !(r.url.starts_with("https://") || r.url.starts_with("http://")) {
        return Err(AppError::Unprocessable(
            "Profile URL must start with https://".into(),
        ));
    }
    let exists: Option<Uuid> =
        sqlx::query_scalar("SELECT profile_id FROM creator_profile WHERE profile_id = $1")
            .bind(ctx.profile_id)
            .fetch_optional(&st.db)
            .await?;
    if exists.is_none() {
        return Err(AppError::Conflict(
            "Save your creator profile before adding social accounts.".into(),
        ));
    }
    let handle = r.handle.trim().trim_start_matches('@').to_lowercase();
    let id = Uuid::now_v7();
    let band = shared_kernel::follower_band(r.followers);
    sqlx::query(
        "INSERT INTO social_account (id, profile_id, platform, handle, url, followers, band, provenance) VALUES ($1,$2,$3,$4,$5,$6,$7,'self_declared')",
    )
    .bind(id)
    .bind(ctx.profile_id)
    .bind(&platform)
    .bind(&handle)
    .bind(r.url.trim())
    .bind(r.followers)
    .bind(band)
    .execute(&st.db)
    .await
    .map_err(|e| match AppError::from(e) {
        AppError::Conflict(_) => AppError::Conflict(format!("@{handle} on {platform} is already registered.")),
        o => o,
    })?;
    Ok(Json(
        json!({ "id": id, "platform": platform, "handle": handle, "followers": r.followers, "band": band, "provenance": "self_declared" }),
    ))
}

#[derive(Deserialize)]
pub struct SuggestReq {
    pub text: String,
}

pub async fn suggest_tags(_a: Authed, Json(r): Json<SuggestReq>) -> AppResult<Json<Value>> {
    Ok(Json(
        json!({ "tags": domain::tagging::suggest_tags(&r.text, 5), "source": "rules-v1", "note": "Suggestions only — please confirm." }),
    ))
}

pub async fn categories() -> Json<Value> {
    Json(
        json!({ "categories": domain::tagging::all_categories(), "platforms": PLATFORMS, "brand_links": BRAND_LINKS, "formats": FORMATS,
                "broad_keywords": domain::keywords::broad_examples(), "max_keywords": domain::keywords::MAX_KEYWORDS }),
    )
}

#[derive(Deserialize)]
pub struct LeadUpdate {
    pub lead_type: String,
    pub coverage: Vec<String>,
    pub capacity: i32,
    #[serde(default)]
    pub experience: String,
}

pub async fn put_lead(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Json(r): Json<LeadUpdate>,
) -> AppResult<Json<Value>> {
    ctx.require(&["lead"])?;
    if !["individual", "group", "agency"].contains(&r.lead_type.as_str()) {
        return Err(AppError::Unprocessable(
            "Lead type must be individual, group or agency.".into(),
        ));
    }
    if !(1..=100_000).contains(&r.capacity) {
        return Err(AppError::Unprocessable(
            "Capacity must be between 1 and 100,000 participants.".into(),
        ));
    }
    let coverage: Vec<String> = clean_list(r.coverage, 30);
    if coverage.is_empty() {
        return Err(AppError::Unprocessable(
            "Add at least one city you can cover.".into(),
        ));
    }
    sqlx::query(
        "INSERT INTO lead_profile (profile_id, lead_type, coverage, capacity, experience) VALUES ($1,$2,$3,$4,$5)
         ON CONFLICT (profile_id) DO UPDATE SET lead_type=$2, coverage=$3, capacity=$4, experience=$5",
    )
    .bind(ctx.profile_id)
    .bind(&r.lead_type)
    .bind(&coverage)
    .bind(r.capacity)
    .bind(r.experience.trim())
    .execute(&st.db)
    .await?;
    get_lead_json(&st, ctx.profile_id).await.map(Json)
}

pub async fn get_lead_json(st: &AppState, id: Uuid) -> AppResult<Value> {
    let row: Option<(String, Vec<String>, i32, String, i32)> =
        sqlx::query_as("SELECT lead_type, coverage, capacity, experience, completed_campaigns FROM lead_profile WHERE profile_id = $1")
            .bind(id)
            .fetch_optional(&st.db)
            .await?;
    match row {
        Some((t, c, cap, e, done)) => Ok(
            json!({ "profile_id": id, "exists": true, "lead_type": t, "coverage": c, "capacity": cap, "experience": e, "completed_campaigns": done }),
        ),
        None => Ok(json!({ "profile_id": id, "exists": false })),
    }
}

pub async fn get_my_lead(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    ctx.require(&["lead"])?;
    get_lead_json(&st, ctx.profile_id).await.map(Json)
}

#[derive(Deserialize)]
pub struct ParticipantUpdate {
    pub city: String,
    #[serde(default)]
    pub languages: Vec<String>,
    #[serde(default)]
    pub devices: Vec<String>,
    pub is_adult: bool,
}

pub async fn put_participant(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Json(r): Json<ParticipantUpdate>,
) -> AppResult<Json<Value>> {
    ctx.require(&["participant"])?;
    if !r.is_adult {
        return Err(AppError::Forbidden(
            "Paid tasks are open to adults (18+) only during the pilot.".into(),
        ));
    }
    if r.city.trim().is_empty() {
        return Err(AppError::Unprocessable("City is required.".into()));
    }
    sqlx::query(
        "INSERT INTO participant_profile (profile_id, city, languages, devices, is_adult) VALUES ($1,$2,$3,$4,true)
         ON CONFLICT (profile_id) DO UPDATE SET city=$2, languages=$3, devices=$4, is_adult=true",
    )
    .bind(ctx.profile_id)
    .bind(r.city.trim().to_lowercase())
    .bind(clean_list(r.languages, 8))
    .bind(clean_list(r.devices, 8))
    .execute(&st.db)
    .await?;
    // Participants are self-attested adults; approve automatically (risk-based verification).
    sqlx::query("UPDATE role_profile SET verification_status = 'approved' WHERE id = $1 AND verification_status = 'pending'")
        .bind(ctx.profile_id)
        .execute(&st.db)
        .await?;
    get_my_participant(State(st), ctx).await
}

pub async fn get_my_participant(
    State(st): State<AppState>,
    ctx: AuthCtx,
) -> AppResult<Json<Value>> {
    ctx.require(&["participant"])?;
    let row: Option<(Option<String>, Vec<String>, Vec<String>)> = sqlx::query_as(
        "SELECT city, languages, devices FROM participant_profile WHERE profile_id = $1",
    )
    .bind(ctx.profile_id)
    .fetch_optional(&st.db)
    .await?;
    Ok(Json(match row {
        Some((c, l, d)) => json!({ "exists": true, "city": c, "languages": l, "devices": d }),
        None => json!({ "exists": false }),
    }))
}
