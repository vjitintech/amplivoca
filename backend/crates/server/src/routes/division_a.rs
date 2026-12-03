//! Division A: briefs, creator discovery, matching and invitations.
use axum::{
    extract::{Path, Query, State},
    Json,
};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::AuthCtx,
    error::{AppError, AppResult},
    state::AppState,
};

#[derive(Deserialize)]
pub struct BriefReq {
    pub title: String,
    pub objective: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub keywords: Vec<String>,
    pub platforms: Vec<String>,
    #[serde(default)]
    pub cities: Vec<String>,
    #[serde(default)]
    pub formats: Vec<String>,
    pub budget_min: i64,
    pub budget_max: i64,
    #[serde(default)]
    pub exclusions: String,
    #[serde(default = "public")]
    pub visibility: String,
}
fn public() -> String {
    "public".into()
}

fn lower(v: Vec<String>) -> Vec<String> {
    let mut o: Vec<String> = v
        .into_iter()
        .map(|x| x.trim().to_lowercase())
        .filter(|x| !x.is_empty())
        .collect();
    o.sort();
    o.dedup();
    o
}

pub async fn create_brief(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Json(r): Json<BriefReq>,
) -> AppResult<Json<Value>> {
    ctx.require(&["business"])?;
    ctx.require_approved()?;
    crate::routes::brands::require_current(&st, ctx.profile_id).await?;
    let mut problems = vec![];
    if r.title.trim().len() < 5 {
        problems.push("Title must be at least 5 characters.");
    }
    if r.objective.trim().len() < 20 {
        problems.push("Describe the objective in at least 20 characters.");
    }
    let keywords = domain::keywords::normalise(&r.keywords);
    let category = match r
        .category
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
    {
        Some(c) => c.to_lowercase(),
        None => "general".to_string(),
    };
    let kw_problems = domain::keywords::problems(&keywords, 0);
    if keywords.is_empty() && category == "general" {
        problems.push("Add at least one keyword describing your product, audience or niche.");
    } else if category != "general"
        && !domain::tagging::all_categories().contains(&category.as_str())
    {
        problems.push("Choose a valid category.");
    }
    let kw_msg = kw_problems.join(" ");
    if !kw_msg.is_empty() {
        problems.push(&kw_msg);
    }
    if r.platforms.is_empty() {
        problems.push("Choose at least one platform.");
    }
    if r.budget_min <= 0 || r.budget_max < r.budget_min {
        problems.push("Budget range is invalid.");
    }
    if !["public", "private"].contains(&r.visibility.as_str()) {
        problems.push("Visibility must be public or private.");
    }
    if !problems.is_empty() {
        return Err(AppError::Unprocessable(problems.join(" ")));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO brief (id, owner_profile, title, objective, category, platforms, cities, formats, budget_min, budget_max, exclusions, visibility, keywords)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)",
    )
    .bind(id)
    .bind(ctx.profile_id)
    .bind(r.title.trim())
    .bind(r.objective.trim())
    .bind(&category)
    .bind(lower(r.platforms))
    .bind(lower(r.cities))
    .bind(lower(r.formats))
    .bind(r.budget_min)
    .bind(r.budget_max)
    .bind(r.exclusions.trim())
    .bind(&r.visibility)
    .bind(&keywords)
    .execute(&st.db)
    .await?;
    brief_json(&st, id).await.map(Json)
}

type BriefRow = (
    Uuid,
    Uuid,
    String,
    String,
    String,
    Vec<String>,
    Vec<String>,
    Vec<String>,
    i64,
    i64,
    String,
    String,
    String,
    chrono::DateTime<chrono::Utc>,
    Vec<String>,
);

const BRIEF_COLS: &str = "id, owner_profile, title, objective, category, platforms, cities, formats, budget_min, budget_max, exclusions, visibility, status, created_at, keywords";

fn brief_value(b: BriefRow) -> Value {
    let (
        id,
        owner,
        title,
        objective,
        category,
        platforms,
        cities,
        formats,
        bmin,
        bmax,
        excl,
        vis,
        status,
        at,
        keywords,
    ) = b;
    json!({ "id": id, "owner_profile": owner, "title": title, "objective": objective, "category": category, "platforms": platforms,
            "cities": cities, "formats": formats, "budget_min": bmin, "budget_max": bmax, "exclusions": excl, "visibility": vis,
            "status": status, "created_at": at, "keywords": keywords })
}

pub async fn load_brief(st: &AppState, id: Uuid) -> AppResult<BriefRow> {
    Ok(
        sqlx::query_as(&format!("SELECT {BRIEF_COLS} FROM brief WHERE id = $1"))
            .bind(id)
            .fetch_one(&st.db)
            .await?,
    )
}

async fn brief_json(st: &AppState, id: Uuid) -> AppResult<Value> {
    let b = load_brief(st, id).await?;
    let mut v = brief_value(b);
    let counts: (i64, i64) = sqlx::query_as("SELECT count(*), count(*) FILTER (WHERE status = 'accepted') FROM invitation WHERE brief_id = $1")
        .bind(id)
        .fetch_one(&st.db)
        .await?;
    v["invitations"] = json!({ "sent": counts.0, "accepted": counts.1 });
    Ok(v)
}

pub async fn list_briefs(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    let rows: Vec<BriefRow> = if ctx.role == "business" {
        sqlx::query_as(&format!(
            "SELECT {BRIEF_COLS} FROM brief WHERE owner_profile = $1 ORDER BY created_at DESC"
        ))
        .bind(ctx.profile_id)
        .fetch_all(&st.db)
        .await?
    } else {
        sqlx::query_as(&format!("SELECT {BRIEF_COLS} FROM brief WHERE visibility = 'public' AND status = 'open' ORDER BY created_at DESC LIMIT 100"))
            .fetch_all(&st.db)
            .await?
    };
    Ok(Json(
        json!({ "items": rows.into_iter().map(brief_value).collect::<Vec<_>>() }),
    ))
}

pub async fn get_brief(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let b = load_brief(&st, id).await?;
    let is_owner = b.1 == ctx.profile_id;
    let invited: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM invitation WHERE brief_id = $1 AND creator_profile = $2)",
    )
    .bind(id)
    .bind(ctx.profile_id)
    .fetch_one(&st.db)
    .await?;
    if !is_owner && b.11 != "public" && !invited {
        return Err(AppError::NotFound);
    }
    brief_json(&st, id).await.map(Json)
}

#[derive(Deserialize)]
pub struct SearchQ {
    pub q: Option<String>,
    pub category: Option<String>,
    pub city: Option<String>,
    pub platform: Option<String>,
    pub band: Option<String>,
    pub limit: Option<i64>,
}

pub type CreatorRow = (
    Uuid,
    String,
    String,
    Vec<String>,
    Option<String>,
    Vec<String>,
    Option<i64>,
    Option<i64>,
    Option<f64>,
    String,
    serde_json::Value,
    Option<Uuid>,
);

/// Creators eligible to appear in discovery: available and not rejected/suspended.
pub const CREATOR_SELECT: &str = "SELECT c.profile_id, a.display_name, c.bio, c.tags, c.city, c.formats, c.rate_min, c.rate_max,
        c.engagement_rate::float8, rp.verification_status,
        COALESCE((SELECT json_agg(json_build_object('platform', s.platform, 'handle', s.handle, 'followers', s.followers, 'band', s.band, 'provenance', s.provenance, 'ownership', s.ownership, 'url', s.url) ORDER BY s.followers DESC)
                  FROM social_account s WHERE s.profile_id = c.profile_id), '[]'::json), a.avatar_media
     FROM creator_profile c JOIN role_profile rp ON rp.id = c.profile_id JOIN account a ON a.id = rp.account_id
     WHERE c.available AND rp.verification_status IN ('pending','approved') AND a.status = 'active'";

pub fn creator_card(r: &CreatorRow) -> Value {
    let (id, name, bio, tags, city, formats, rmin, rmax, er, vs, socials, avatar) = r;
    json!({ "profile_id": id, "display_name": name, "avatar_url": crate::routes::media::url(*avatar), "bio": bio, "tags": tags, "city": city, "formats": formats, "rate_min": rmin,
            "rate_max": rmax, "engagement_rate": er, "verification_status": vs, "socials": socials })
}

pub async fn search_creators(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Query(q): Query<SearchQ>,
) -> AppResult<Json<Value>> {
    ctx.require(&["business", "admin"])?;
    let sql = format!(
        "{CREATOR_SELECT}
          AND ($1::text IS NULL OR a.display_name ILIKE '%'||$1||'%' OR c.bio ILIKE '%'||$1||'%' OR array_to_string(c.tags,' ') ILIKE '%'||$1||'%')
          AND ($2::text IS NULL OR $2 = ANY(c.tags))
          AND ($3::text IS NULL OR lower(c.city) = lower($3))
          AND ($4::text IS NULL OR EXISTS (SELECT 1 FROM social_account s WHERE s.profile_id = c.profile_id AND s.platform = $4))
          AND ($5::text IS NULL OR EXISTS (SELECT 1 FROM social_account s WHERE s.profile_id = c.profile_id AND s.band = $5))
         ORDER BY (rp.verification_status = 'approved') DESC, c.engagement_rate DESC NULLS LAST, a.display_name
         LIMIT $6"
    );
    let nz = |o: Option<String>| o.map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty());
    let rows: Vec<CreatorRow> = sqlx::query_as(&sql)
        .bind(nz(q.q))
        .bind(nz(q.category))
        .bind(nz(q.city))
        .bind(nz(q.platform))
        .bind(nz(q.band))
        .bind(q.limit.unwrap_or(30).clamp(1, 100))
        .fetch_all(&st.db)
        .await?;
    Ok(Json(
        json!({ "items": rows.iter().map(creator_card).collect::<Vec<_>>() }),
    ))
}

// ---------------- T06: matching ----------------

pub async fn brief_matches(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    ctx.require(&["business"])?;
    let b = load_brief(&st, id).await?;
    if b.1 != ctx.profile_id {
        return Err(AppError::NotFound);
    }
    let keywords = b.14.clone();
    let (category, platforms, cities, formats, bmin, bmax, exclusions) = (
        b.4.clone(),
        b.5.clone(),
        b.6.clone(),
        b.7.clone(),
        b.8,
        b.9,
        b.10.to_lowercase(),
    );
    let excluded: Vec<String> = exclusions
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 2)
        .map(str::to_string)
        .collect();
    let rows: Vec<CreatorRow> = sqlx::query_as(&format!(
        "{CREATOR_SELECT} AND c.profile_id <> ALL($1) LIMIT 500"
    ))
    .bind(Vec::<Uuid>::new())
    .fetch_all(&st.db)
    .await?;
    let invited: Vec<(Uuid, String)> =
        sqlx::query_as("SELECT creator_profile, status FROM invitation WHERE brief_id = $1")
            .bind(id)
            .fetch_all(&st.db)
            .await?;
    let spec = domain::matching::BriefSpec {
        category: &category,
        keywords: &keywords,
        cities: &cities,
        platforms: &platforms,
        formats: &formats,
        budget_min: bmin,
        budget_max: bmax,
    };
    let mut out: Vec<(u8, Value)> = rows
        .iter()
        .filter(|r| !r.3.iter().any(|t| excluded.contains(t)))
        .map(|r| {
            let socials: Vec<(String, String)> = r
                .10
                .as_array()
                .map(|a| a.iter().map(|s| (s["platform"].as_str().unwrap_or_default().to_string(), s["provenance"].as_str().unwrap_or_default().to_string())).collect())
                .unwrap_or_default();
            let cs = domain::matching::CreatorSpec { tags: &r.3, city: r.4.as_deref(), platforms: &socials, formats: &r.5, engagement_rate: r.8, rate_min: r.6, rate_max: r.7 };
            let m = domain::matching::score(&spec, &cs, &domain::matching::DEFAULT_WEIGHTS);
            let inv = invited.iter().find(|(p, _)| *p == r.0).map(|(_, s)| s.clone());
            (m.score, json!({ "creator": creator_card(r), "score": m.score, "confidence": m.confidence, "reasons": m.reasons, "factors": m.factors, "invitation": inv }))
        })
        .collect();
    out.sort_by_key(|x| std::cmp::Reverse(x.0));
    out.truncate(20);
    Ok(Json(
        json!({ "brief_id": id, "weights": domain::matching::DEFAULT_WEIGHTS, "items": out.into_iter().map(|(_, v)| v).collect::<Vec<_>>(),
                    "disclaimer": "Match scores are a decision aid based on profile data. They are not a guarantee of reach or results." }),
    ))
}

// ---------------- T07: invitations ----------------

#[derive(Deserialize)]
pub struct InviteReq {
    pub creator_profile: Uuid,
    #[serde(default)]
    pub message: String,
}

pub async fn invite(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Json(r): Json<InviteReq>,
) -> AppResult<Json<Value>> {
    ctx.require(&["business"])?;
    ctx.require_approved()?;
    let b = load_brief(&st, id).await?;
    if b.1 != ctx.profile_id {
        return Err(AppError::NotFound);
    }
    if b.12 != "open" {
        return Err(AppError::Conflict("This brief is closed.".into()));
    }
    let eligible: Option<String> = sqlx::query_scalar(
        "SELECT rp.verification_status FROM creator_profile c JOIN role_profile rp ON rp.id = c.profile_id WHERE c.profile_id = $1 AND c.available",
    )
    .bind(r.creator_profile)
    .fetch_optional(&st.db)
    .await?;
    match eligible.as_deref() {
        Some("pending") | Some("approved") => {}
        Some(_) => {
            return Err(AppError::Conflict(
                "This creator cannot receive invitations right now.".into(),
            ))
        }
        None => return Err(AppError::NotFound),
    }
    if r.message.len() > 1000 {
        return Err(AppError::Unprocessable(
            "Message must be 1,000 characters or fewer.".into(),
        ));
    }
    let inv = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO invitation (id, brief_id, creator_profile, message) VALUES ($1,$2,$3,$4)",
    )
    .bind(inv)
    .bind(id)
    .bind(r.creator_profile)
    .bind(r.message.trim())
    .execute(&st.db)
    .await
    .map_err(|e| match AppError::from(e) {
        AppError::Conflict(_) => {
            AppError::Conflict("You have already invited this creator to this brief.".into())
        }
        o => o,
    })?;
    st.hub.publish(
        r.creator_profile,
        "invitation.received",
        json!({ "invitation_id": inv, "brief_id": id, "title": b.2 }),
    );
    let brand = crate::routes::notifications::name_of(&st, ctx.profile_id).await;
    crate::routes::notifications::send(
        &st,
        r.creator_profile,
        "invitation",
        &format!("{brand} invited you to “{}”", b.2),
        "Open Invitations to read the brief and accept or decline.",
        Some("/invitations".into()),
    )
    .await;
    Ok(Json(json!({ "id": inv, "status": "sent" })))
}

pub async fn my_invitations(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    ctx.require(&["creator"])?;
    let rows: Vec<(Uuid, String, String, chrono::DateTime<chrono::Utc>, Uuid, String, String, String, Vec<String>, i64, i64, Option<String>, String, Option<Uuid>, Vec<String>, serde_json::Value)> = sqlx::query_as(
        "SELECT i.id, i.status, i.message, i.created_at, b.id, b.title, b.objective, b.category, b.platforms, b.budget_min, b.budget_max,
                o.legal_name, a.display_name, d.id, b.keywords, json_build_object('profile', b.owner_profile, 'logo', o.logo_media)
         FROM invitation i JOIN brief b ON b.id = i.brief_id
         JOIN role_profile rp ON rp.id = b.owner_profile JOIN account a ON a.id = rp.account_id
         LEFT JOIN organisation o ON o.owner_profile = b.owner_profile
         LEFT JOIN deal d ON d.source_id = i.id
         WHERE i.creator_profile = $1 ORDER BY i.created_at DESC",
    )
    .bind(ctx.profile_id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(
        json!({ "items": rows.into_iter().map(|(id, status, msg, at, bid, title, obj, cat, plats, bmin, bmax, org, owner, deal, kws, brand)| json!({
        "id": id, "status": status, "message": msg, "created_at": at, "deal_id": deal,
        "brief": { "id": bid, "title": title, "objective": obj, "category": cat, "keywords": kws, "platforms": plats, "budget_min": bmin, "budget_max": bmax },
        "from": org.unwrap_or(owner), "from_profile": brand["profile"], "from_logo": brand["logo"].as_str().map(|l| format!("/media/{l}"))
    })).collect::<Vec<_>>() }),
    ))
}

#[derive(Deserialize)]
pub struct RespondReq {
    pub accept: bool,
}

pub async fn respond(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Json(r): Json<RespondReq>,
) -> AppResult<Json<Value>> {
    ctx.require(&["creator"])?;
    let mut tx = st.db.begin().await?;
    let row: Option<(String, Uuid, Uuid)> = sqlx::query_as(
        "SELECT i.status, b.owner_profile, b.id FROM invitation i JOIN brief b ON b.id = i.brief_id WHERE i.id = $1 AND i.creator_profile = $2 FOR UPDATE OF i",
    )
    .bind(id)
    .bind(ctx.profile_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (status, owner, brief) = row.ok_or(AppError::NotFound)?;
    if status != "sent" {
        return Err(AppError::Conflict(format!(
            "This invitation is already {status}."
        )));
    }
    let next = if r.accept { "accepted" } else { "declined" };
    sqlx::query("UPDATE invitation SET status = $2 WHERE id = $1")
        .bind(id)
        .bind(next)
        .execute(&mut *tx)
        .await?;
    let mut deal_id = None;
    if r.accept {
        // Chat and negotiation open only after the creator accepts.
        let d = Uuid::now_v7();
        sqlx::query("INSERT INTO deal (id, division, source_id, owner_profile, provider_profile) VALUES ($1,'a',$2,$3,$4)")
            .bind(d)
            .bind(id)
            .bind(owner)
            .bind(ctx.profile_id)
            .execute(&mut *tx)
            .await?;
        deal_id = Some(d);
    }
    tx.commit().await?;
    st.hub.publish(
        owner,
        "invitation.responded",
        json!({ "invitation_id": id, "brief_id": brief, "status": next, "deal_id": deal_id }),
    );
    let creator = crate::routes::notifications::name_of(&st, ctx.profile_id).await;
    crate::routes::notifications::send(
        &st,
        owner,
        "invitation",
        &format!(
            "{creator} {} your invitation",
            if r.accept { "accepted" } else { "declined" }
        ),
        if r.accept {
            "A Deal Room is open: agree the offer and milestones there."
        } else {
            ""
        },
        deal_id.map(|d| format!("/deals/{d}")),
    )
    .await;
    Ok(Json(
        json!({ "id": id, "status": next, "deal_id": deal_id }),
    ))
}
