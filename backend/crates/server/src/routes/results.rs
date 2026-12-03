//! T26: one results view for a brand — creator deals (Amplify) and customer campaigns (Pulse)
//! side by side, with cost per result and the best-performing creators.
use axum::{extract::State, Json};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{auth::AuthCtx, error::AppResult, state::AppState};

type DealRow = (Uuid, String, String, Uuid, String, i64, i64, i64, i64);
type CampRow = (Uuid, String, String, i32, i64, i64, i64, i64, Option<f64>);

fn per(cost: i64, n: i64) -> Option<i64> {
    (n > 0 && cost > 0).then(|| cost / n)
}

pub async fn overview(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    ctx.require(&["business"])?;
    let deals: Vec<DealRow> = sqlx::query_as(
        "SELECT d.id, COALESCE(d.title, b.title, 'Creator deal'), a.display_name, d.provider_profile, d.status,
                COALESCE((SELECT sum(m.amount) FROM milestone m WHERE m.deal_id = d.id AND m.status <> 'refunded'), 0)::bigint,
                COALESCE(t.clicks, 0),
                COALESCE((SELECT sum(s.orders) FROM deal_sale s WHERE s.deal_id = d.id), 0)::bigint,
                COALESCE((SELECT sum(s.revenue) FROM deal_sale s WHERE s.deal_id = d.id), 0)::bigint
           FROM deal d
           JOIN role_profile rp ON rp.id = d.provider_profile JOIN account a ON a.id = rp.account_id
           LEFT JOIN invitation i ON i.id = d.source_id LEFT JOIN brief b ON b.id = i.brief_id
           LEFT JOIN deal_tracking t ON t.deal_id = d.id
          WHERE d.owner_profile = $1 AND d.division = 'a' AND d.status <> 'cancelled'
          ORDER BY d.created_at DESC LIMIT 200",
    )
    .bind(ctx.profile_id)
    .fetch_all(&st.db)
    .await?;
    let camps: Vec<CampRow> = sqlx::query_as(
        "SELECT c.id, c.title, c.status, c.target_participants, c.incentive_per_participant,
                (SELECT count(*) FROM participation p WHERE p.campaign_id = c.id AND p.status IN ('verified','paid')),
                (SELECT count(*) FROM participation p WHERE p.campaign_id = c.id AND p.status = 'paid'),
                (SELECT count(*) FROM feedback_response f JOIN participation p ON p.id = f.participation_id WHERE p.campaign_id = c.id AND p.status NOT IN ('rejected')),
                (SELECT avg(f.rating)::float8 FROM feedback_response f JOIN participation p ON p.id = f.participation_id WHERE p.campaign_id = c.id AND p.status NOT IN ('rejected'))
           FROM campaign c WHERE c.owner_profile = $1 AND c.status <> 'draft'
          ORDER BY c.created_at DESC LIMIT 200",
    )
    .bind(ctx.profile_id)
    .fetch_all(&st.db)
    .await?;

    let (mut a_cost, mut clicks, mut orders, mut revenue) = (0i64, 0i64, 0i64, 0i64);
    let amplify: Vec<Value> = deals
        .iter()
        .map(|(id, title, creator, cp, status, cost, cl, or, rev)| {
            a_cost += cost;
            clicks += cl;
            orders += or;
            revenue += rev;
            json!({ "deal_id": id, "title": title, "creator": creator, "creator_profile": cp, "status": status, "cost": cost,
                    "clicks": cl, "orders": or, "revenue": rev, "cost_per_click": per(*cost, *cl), "cost_per_order": per(*cost, *or) })
        })
        .collect();
    let (mut p_cost, mut responses, mut rated_sum, mut rated_n) = (0i64, 0i64, 0f64, 0i64);
    let pulse: Vec<Value> = camps
        .iter()
        .map(|(id, title, status, target, incentive, verified, paid, fb, avg)| {
            let cost = paid * incentive;
            p_cost += cost;
            responses += fb;
            if let Some(a) = avg {
                rated_sum += a * *fb as f64;
                rated_n += fb;
            }
            json!({ "campaign_id": id, "title": title, "status": status, "target": target, "verified": verified, "responses": fb,
                    "average_rating": avg.map(|a| (a * 10.0).round() / 10.0), "cost": cost, "cost_per_response": per(cost, *fb) })
        })
        .collect();
    let mut best: Vec<&Value> = amplify
        .iter()
        .filter(|d| d["orders"].as_i64().unwrap_or(0) > 0 || d["clicks"].as_i64().unwrap_or(0) > 0)
        .collect();
    best.sort_by_key(|d| {
        std::cmp::Reverse((
            d["revenue"].as_i64().unwrap_or(0),
            d["orders"].as_i64().unwrap_or(0),
            d["clicks"].as_i64().unwrap_or(0),
        ))
    });
    let best: Vec<Value> = best.into_iter().take(5).cloned().collect();
    Ok(Json(json!({
        "totals": {
            "amplify_spend": a_cost, "clicks": clicks, "orders": orders, "revenue": revenue,
            "cost_per_order": per(a_cost, orders),
            "return_on_spend": (a_cost > 0).then(|| (revenue as f64 / a_cost as f64 * 100.0).round() / 100.0),
            "pulse_spend": p_cost, "responses": responses, "cost_per_response": per(p_cost, responses),
            "average_rating": (rated_n > 0).then(|| (rated_sum / rated_n as f64 * 10.0).round() / 10.0),
        },
        "amplify": amplify, "pulse": pulse, "best_creators": best,
    })))
}
