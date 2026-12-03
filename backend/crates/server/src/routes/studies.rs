//! T33: brand lift studies (exposed vs control) and cost per verified customer for Pulse campaigns.
use axum::{
    extract::{Path, State},
    Json,
};
use domain::study::{self, Config};
use serde_json::{json, Map, Value};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::{
    auth::AuthCtx,
    error::{AppError, AppResult},
    routes::division_b::load_campaign,
    state::AppState,
};

pub async fn config_of<'e, E: sqlx::PgExecutor<'e>>(
    ex: E,
    campaign: Uuid,
) -> AppResult<Option<Config>> {
    let v: Option<Option<Value>> = sqlx::query_scalar("SELECT study FROM campaign WHERE id = $1")
        .bind(campaign)
        .fetch_optional(ex)
        .await?;
    Ok(v.flatten().and_then(|v| study::parse(&v).ok()))
}

/// Validate and store a study when a campaign is created.
pub async fn attach(st: &AppState, campaign: Uuid, raw: &Value) -> AppResult<()> {
    let c = study::parse(raw).map_err(AppError::Unprocessable)?;
    sqlx::query("UPDATE campaign SET study = $2 WHERE id = $1")
        .bind(campaign)
        .bind(study::to_json(&c))
        .execute(&st.db)
        .await?;
    Ok(())
}

/// Put a new participant into the smaller group (exposed or control) so the two stay balanced.
pub async fn assign_arm(
    tx: &mut Transaction<'_, Postgres>,
    campaign: Uuid,
    participation: Uuid,
) -> AppResult<Option<&'static str>> {
    let Some(c) = config_of(&mut **tx, campaign).await? else {
        return Ok(None);
    };
    if !study::uses_arms(&c.kind) {
        return Ok(None);
    }
    let (e, k): (i64, i64) = sqlx::query_as(
        "SELECT count(*) FILTER (WHERE arm = 'exposed'), count(*) FILTER (WHERE arm = 'control') FROM participation WHERE campaign_id = $1",
    )
    .bind(campaign)
    .fetch_one(&mut **tx)
    .await?;
    let arm = study::assign_arm(e, k, participation.as_u128().is_multiple_of(2));
    sqlx::query("UPDATE participation SET arm = $2 WHERE id = $1")
        .bind(participation)
        .bind(arm)
        .execute(&mut **tx)
        .await?;
    Ok(Some(arm))
}

/// What a participant sees: the questions, plus the content to watch first only if they are in the exposed group.
/// The group name itself is never shown, so answers are not biased.
pub fn participant_view(c: &Config, arm: Option<&str>) -> Value {
    json!({
        "type": c.kind, "brand": c.brand,
        "watch_first": study::shown_first(c, arm).map(|(url, note)| json!({ "url": url, "note": note })),
        "questions": study::questions(c).iter().map(|q| q.to_json()).collect::<Vec<_>>(),
    })
}

pub async fn participant_study(
    st: &AppState,
    campaign: Uuid,
    participation: Option<Uuid>,
) -> AppResult<Option<Value>> {
    let Some(c) = config_of(&st.db, campaign).await? else {
        return Ok(None);
    };
    let arm: Option<String> = match participation {
        Some(p) => {
            sqlx::query_scalar("SELECT arm FROM participation WHERE id = $1")
                .bind(p)
                .fetch_one(&st.db)
                .await?
        }
        None => None,
    };
    Ok(Some(participant_view(&c, arm.as_deref())))
}

/// Validate study answers at submission; `None` when the campaign has no study.
pub async fn check_answers<'e, E: sqlx::PgExecutor<'e>>(
    ex: E,
    campaign: Uuid,
    answers: Option<&Value>,
) -> AppResult<Option<Map<String, Value>>> {
    let Some(c) = config_of(ex, campaign).await? else {
        return Ok(None);
    };
    let a = answers
        .ok_or_else(|| AppError::Unprocessable("Please answer the study questions.".into()))?;
    study::validate(&c, a)
        .map(Some)
        .map_err(AppError::Unprocessable)
}

/// Spend on a campaign so far: the lead's fee as charged (with platform fee and GST) plus incentives paid.
pub async fn campaign_spend(st: &AppState, campaign: Uuid) -> AppResult<i64> {
    let lead: i64 = sqlx::query_scalar(
        "SELECT COALESCE(sum(e.credit),0)::bigint FROM ledger_entry e JOIN ledger_txn t ON t.id = e.txn_id
         WHERE t.kind = 'release' AND e.credit > 0 AND t.reference IN
           (SELECT 'milestone:' || m.id FROM milestone m JOIN deal d ON d.id = m.deal_id WHERE d.division = 'b' AND d.source_id = $1)",
    )
    .bind(campaign)
    .fetch_one(&st.db)
    .await?;
    let incentives: i64 = sqlx::query_scalar(
        "SELECT COALESCE(sum(credit),0)::bigint FROM ledger_entry e JOIN ledger_txn t ON t.id = e.txn_id
         WHERE t.kind = 'incentive' AND e.account LIKE 'payable:%' AND t.reference IN (SELECT 'participation:' || id FROM participation WHERE campaign_id = $1)",
    )
    .bind(campaign)
    .fetch_one(&st.db)
    .await?;
    Ok(lead + incentives)
}

fn confidence_text(c: &str) -> &'static str {
    match c {
        "95" => "Very likely a real effect (95% confidence)",
        "90" => "Likely a real effect (90% confidence)",
        "too_few" => "Too few answers in each group to tell yet (need at least 10 each)",
        _ => "Could be chance — not enough evidence of a difference yet",
    }
}

/// GET /campaigns/{id}/study — owner or lead. Only quality-checked (verified or paid) answers count.
pub async fn results(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let camp = load_campaign(&st.db, id)
        .await
        .map_err(|_| AppError::NotFound)?;
    if camp.owner_profile != ctx.profile_id && camp.lead_profile != Some(ctx.profile_id) {
        return Err(AppError::NotFound);
    }
    let verified: i64 = sqlx::query_scalar("SELECT count(*) FROM participation WHERE campaign_id = $1 AND status IN ('verified','paid')")
        .bind(id)
        .fetch_one(&st.db)
        .await?;
    let spend = campaign_spend(&st, id).await?;
    let cost = json!({ "spend": spend, "verified_customers": verified, "cost_per_verified": if verified > 0 { Some(spend / verified) } else { None } });
    let Some(c) = config_of(&st.db, id).await? else {
        return Ok(Json(
            json!({ "campaign_id": id, "study": null, "cost": cost }),
        ));
    };
    let rows: Vec<(Option<String>, Value)> = sqlx::query_as(
        "SELECT p.arm, f.answers->'study' FROM participation p JOIN feedback_response f ON f.participation_id = p.id
         WHERE p.campaign_id = $1 AND p.status IN ('verified','paid') AND f.answers ? 'study'",
    )
    .bind(id)
    .fetch_all(&st.db)
    .await?;
    let qs = study::questions(&c);
    let mut metrics = vec![];
    let ab = c.kind == "packaging_ab";
    if study::uses_arms(&c.kind) {
        let n = |arm: &str| rows.iter().filter(|r| r.0.as_deref() == Some(arm)).count() as i64;
        let (ne, nc) = (n("exposed"), n("control"));
        for q in &qs {
            let yes = |arm: &str| {
                rows.iter()
                    .filter(|r| r.0.as_deref() == Some(arm))
                    .filter(|r| study::positive(q.kind, &r.1[q.key]) == Some(true))
                    .count() as i64
            };
            let l = study::lift(yes("exposed"), ne, yes("control"), nc);
            metrics.push(json!({
                "key": q.key, "question": q.text,
                "measure": if q.kind == study::QKind::Scale5 { "answered 4 or 5" } else { "answered yes" },
                "exposed_pct": l.exposed_pct, "control_pct": l.control_pct, "lift_pts": l.lift_pts, "relative_pct": l.relative_pct,
                "z": l.z, "confidence": l.confidence, "confidence_text": confidence_text(l.confidence),
            }));
        }
        return Ok(Json(json!({
            "campaign_id": id, "study": study::to_json(&c), "groups": { "exposed": ne, "control": nc },
            "labels": if ab { ["Design A", "Design B"] } else { ["Saw content", "Did not"] },
            "metrics": metrics, "cost": cost,
            "method": if ab {
                "Participants were split at random into two groups as they joined. One group saw design A, the other design B, and both answered the same questions. Positive points mean design A did better. Only answers that passed the lead's quality check are counted."
            } else {
                "Participants were split at random into two groups as they joined. Only the exposed group watched the content before answering. The same questions went to both groups. Only answers that passed the lead's quality check are counted."
            },
        })));
    }
    let answers: Vec<Value> = rows.into_iter().map(|r| r.1).collect();
    let mut extra = json!({});
    if c.kind == "price" {
        let r: Vec<[f64; 4]> = answers
            .iter()
            .map(|a| {
                ["too_cheap", "bargain", "expensive", "too_expensive"]
                    .map(|k| a[k].as_f64().unwrap_or(0.0))
            })
            .collect();
        extra["price_range"] = match study::van_westendorp(&r) {
            Some(p) => {
                json!({ "too_cheap_below": p.pmc, "optimal": p.opp, "indifferent": p.ipp, "too_expensive_above": p.pme,
                               "note": "Most people find prices between the two ends acceptable. The optimal price is where as many think it too cheap as too expensive." })
            }
            None => json!({ "note": "Need at least 5 answers to work out a price range." }),
        };
    }
    if c.kind == "nps" {
        let scores: Vec<i64> = answers
            .iter()
            .filter_map(|a| a["recommend"].as_i64())
            .collect();
        extra["nps"] = match study::nps(&scores) {
            Some((score, p, pa, d)) => {
                json!({ "score": score, "promoters_pct": p, "passives_pct": pa, "detractors_pct": d })
            }
            None => Value::Null,
        };
    }
    Ok(Json(json!({
        "campaign_id": id, "study": study::to_json(&c), "responses": answers.len(),
        "questions": study::summarise(&c, &answers), "extra": extra, "cost": cost,
        "method": "Everyone answered the same fixed questions. Only answers that passed the lead's quality check are counted; all answers are included whatever they say.",
    })))
}
