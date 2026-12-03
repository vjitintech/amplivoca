//! T38: guided growth loop for brands (learn → brief → launch → measure → scale), driven by real progress.
use axum::{
    extract::{Query, State},
    Json,
};
use domain::growth::{brief_keywords, steps, Progress};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::AuthCtx,
    error::{AppError, AppResult},
    state::AppState,
};

fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub async fn get(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    ctx.require(&["business"])?;
    let me = ctx.profile_id;
    #[allow(clippy::type_complexity)]
    let (fc, va, briefs, posts, ls, la, rehires): (i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT
           (SELECT count(*) FROM campaign WHERE owner_profile = $1 AND status <> 'draft' AND COALESCE(study->>'type','') <> 'brand_lift'),
           (SELECT count(*) FROM participation p JOIN campaign c ON c.id = p.campaign_id
              WHERE c.owner_profile = $1 AND COALESCE(c.study->>'type','') <> 'brand_lift' AND p.status IN ('verified','paid')),
           (SELECT count(*) FROM brief WHERE owner_profile = $1),
           (SELECT count(*) FROM live_post lp JOIN deal d ON d.id = lp.deal_id WHERE d.owner_profile = $1),
           (SELECT count(*) FROM campaign WHERE owner_profile = $1 AND status <> 'draft' AND study->>'type' = 'brand_lift'),
           (SELECT count(*) FROM participation p JOIN campaign c ON c.id = p.campaign_id
              WHERE c.owner_profile = $1 AND c.study->>'type' = 'brand_lift' AND p.status IN ('verified','paid')),
           (SELECT count(*) FROM deal WHERE owner_profile = $1 AND rehire_of IS NOT NULL)",
    )
    .bind(me)
    .fetch_one(&st.db)
    .await?;
    let p = Progress {
        feedback_campaigns: fc,
        verified_answers: va,
        briefs,
        live_posts: posts,
        lift_studies: ls,
        lift_answers: la,
        repeat_hires: rehires,
    };
    let learn_campaign: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM campaign WHERE owner_profile = $1 AND status <> 'draft' AND COALESCE(study->>'type','') <> 'brand_lift' ORDER BY created_at DESC LIMIT 1",
    )
    .bind(me)
    .fetch_optional(&st.db)
    .await?;
    let lift_campaign: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM campaign WHERE owner_profile = $1 AND status <> 'draft' AND study->>'type' = 'brand_lift' ORDER BY created_at DESC LIMIT 1",
    )
    .bind(me)
    .fetch_optional(&st.db)
    .await?;
    let post: Option<String> = sqlx::query_scalar(
        "SELECT lp.url FROM live_post lp JOIN deal d ON d.id = lp.deal_id WHERE d.owner_profile = $1 ORDER BY lp.created_at DESC LIMIT 1",
    )
    .bind(me)
    .fetch_optional(&st.db)
    .await?;
    let brand = crate::routes::notifications::name_of(&st, me).await;
    let out: Vec<Value> = steps(&p)
        .into_iter()
        .map(|s| {
            let (label, href) = match s.key {
                "learn" => match (s.state, learn_campaign) {
                    ("done", Some(id)) => ("See what customers said", format!("/campaigns/{id}")),
                    _ => ("Start a customer study", "/campaigns/new?study=taste".to_string()),
                },
                "brief" => match learn_campaign {
                    Some(id) => ("Write a brief from the feedback", format!("/briefs/new?from_campaign={id}")),
                    None => ("Write a creator brief", "/briefs/new".to_string()),
                },
                "launch" => ("Find and hire creators", "/briefs".to_string()),
                "measure" => match (s.state, lift_campaign, &post) {
                    ("done", Some(id), _) => ("See the lift results", format!("/campaigns/{id}")),
                    (_, _, Some(u)) => ("Measure lift on your live post", format!("/campaigns/new?study=brand_lift&url={}&brand={}", enc(u), enc(&brand))),
                    _ => ("Set up a brand lift study", "/campaigns/new?study=brand_lift".to_string()),
                },
                _ => ("See your best creators", "/results".to_string()),
            };
            json!({ "key": s.key, "title": s.title, "why": s.why, "state": s.state, "evidence": s.evidence, "action": { "label": label, "href": href } })
        })
        .collect();
    let done = out.iter().filter(|s| s["state"] == "done").count();
    Ok(Json(
        json!({ "steps": out, "done": done, "total": 5, "next": out.iter().find(|s| s["state"] == "next").cloned() }),
    ))
}

#[derive(Deserialize)]
pub struct DraftQ {
    pub campaign: Uuid,
}

/// A creator brief drafted from a feedback campaign: what customers liked becomes the angle and keywords;
/// the top concern is something creators should address honestly.
pub async fn brief_draft(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Query(q): Query<DraftQ>,
) -> AppResult<Json<Value>> {
    ctx.require(&["business"])?;
    let c: Option<(String, Option<Value>)> =
        sqlx::query_as("SELECT title, study FROM campaign WHERE id = $1 AND owner_profile = $2")
            .bind(q.campaign)
            .bind(ctx.profile_id)
            .fetch_optional(&st.db)
            .await?;
    let (title, study) = c.ok_or(AppError::NotFound)?;
    let answers: Vec<Value> = sqlx::query_scalar(
        "SELECT f.answers FROM feedback_response f JOIN participation p ON p.id = f.participation_id
         WHERE p.campaign_id = $1 AND p.status IN ('verified','paid')",
    )
    .bind(q.campaign)
    .fetch_all(&st.db)
    .await?;
    let text = |keys: &[&str]| -> Vec<String> {
        answers
            .iter()
            .flat_map(|a| {
                keys.iter().filter_map(move |k| {
                    a.get(*k)
                        .or_else(|| a.get("study").and_then(|s| s.get(*k)))
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
            })
            .collect()
    };
    let liked = domain::campaign::themes(&text(&["what_worked", "best", "comment"]), 8);
    let concerns = domain::campaign::themes(&text(&["what_to_improve", "worst"]), 3);
    let keywords = brief_keywords(&liked, 6);
    let product = study
        .as_ref()
        .and_then(|s| s["brand"].as_str())
        .map(str::to_string)
        .unwrap_or(title.clone());
    let liked_txt = keywords
        .iter()
        .take(3)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    let concern = concerns.first().map(|c| c.0.clone());
    let mut objective = format!(
        "In our customer study ({} checked answers), people liked {} most about {product}. Show this honestly in real use for people like them.",
        answers.len(),
        if liked_txt.is_empty() { "several things".into() } else { liked_txt },
    );
    if let Some(c) = &concern {
        objective.push_str(&format!(
            " Address the most common concern (\"{c}\") instead of hiding it."
        ));
    }
    Ok(Json(json!({
        "title": format!("Creator content for {product}"),
        "objective": objective,
        "keywords": keywords,
        "liked": liked.iter().map(|(w, n)| json!({ "theme": w, "mentions": n })).collect::<Vec<_>>(),
        "concerns": concerns.iter().map(|(w, n)| json!({ "theme": w, "mentions": n })).collect::<Vec<_>>(),
        "responses": answers.len(),
    })))
}
