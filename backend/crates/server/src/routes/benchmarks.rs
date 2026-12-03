//! T42: Amplivoca India Index — anonymised benchmarks across all brands and creators, plus a brand's own
//! numbers against them. Cells with fewer than 5 samples or 3 brands are withheld.
use axum::{extract::State, Json};
use domain::benchmarks::{cell, compare_cost, share, Stats};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::{AuthCtx, Authed},
    error::AppResult,
    routes::studies::campaign_spend,
    state::AppState,
};

const BANDS: &[&str] = &["nano", "micro", "mid", "macro", "mega"];

fn rupees(s: Option<Stats>) -> Value {
    match s {
        Some(s) => {
            json!({ "n": s.n, "p25": (s.p25 / 100.0).round(), "median": (s.median / 100.0).round(), "p75": (s.p75 / 100.0).round() })
        }
        None => Value::Null,
    }
}

fn plain(s: Option<Stats>) -> Value {
    s.map(|s| json!({ "n": s.n, "p25": s.p25, "median": s.median, "p75": s.p75 }))
        .unwrap_or(Value::Null)
}

struct Samples {
    deal_by_band: Vec<(String, f64, Uuid)>,
    cpo: Vec<(f64, Uuid)>,
    cpc: Vec<(f64, Uuid)>,
    cpv: Vec<(String, f64, Uuid)>,
    lift: Vec<(f64, Uuid)>,
    days_to_pay: Vec<(f64, Uuid)>,
}

async fn samples(st: &AppState) -> AppResult<Samples> {
    let deals: Vec<(Uuid, i64, i64, i64, i64, i64, Option<f64>)> = sqlx::query_as(
        "SELECT d.owner_profile,
                COALESCE((SELECT sum(amount) FROM milestone m WHERE m.deal_id = d.id), 0)::bigint,
                COALESCE((SELECT max(followers) FROM social_account s WHERE s.profile_id = d.provider_profile), 0),
                COALESCE((SELECT sum(orders) FROM deal_sale x WHERE x.deal_id = d.id), 0)::bigint,
                COALESCE((SELECT clicks FROM deal_tracking t WHERE t.deal_id = d.id), 0),
                (CASE WHEN d.status = 'completed' THEN 1 ELSE 0 END)::bigint,
                (SELECT EXTRACT(EPOCH FROM (min(t.created_at) - (SELECT min(accepted_at) FROM terms_version v WHERE v.deal_id = d.id))) / 86400.0
                   FROM ledger_txn t WHERE t.kind = 'release' AND t.reference IN (SELECT 'milestone:' || m.id FROM milestone m WHERE m.deal_id = d.id))::float8
         FROM deal d WHERE d.division = 'a' ORDER BY d.created_at DESC LIMIT 2000",
    )
    .fetch_all(&st.db)
    .await?;
    let mut s = Samples {
        deal_by_band: vec![],
        cpo: vec![],
        cpc: vec![],
        cpv: vec![],
        lift: vec![],
        days_to_pay: vec![],
    };
    for (brand, value, followers, orders, clicks, completed, days) in deals {
        if completed == 1 && value > 0 {
            s.deal_by_band.push((
                shared_kernel::follower_band(followers).to_string(),
                value as f64,
                brand,
            ));
        }
        if value > 0 && orders > 0 {
            s.cpo.push((value as f64 / orders as f64, brand));
        }
        if value > 0 && clicks > 0 {
            s.cpc.push((value as f64 / clicks as f64, brand));
        }
        if let Some(d) = days.filter(|d| *d >= 0.0) {
            s.days_to_pay.push((d, brand));
        }
    }
    let camps: Vec<(Uuid, Uuid, String, Option<Value>, i64)> = sqlx::query_as(
        "SELECT c.id, c.owner_profile, c.kind, c.study,
                (SELECT count(*) FROM participation p WHERE p.campaign_id = c.id AND p.status IN ('verified','paid'))
         FROM campaign c WHERE c.status NOT IN ('draft','published','cancelled') ORDER BY c.created_at DESC LIMIT 300",
    )
    .fetch_all(&st.db)
    .await?;
    for (id, brand, kind, study, verified) in camps {
        if verified > 0 {
            let spend = campaign_spend(st, id).await?;
            if spend > 0 {
                s.cpv.push((kind, spend as f64 / verified as f64, brand));
            }
        }
        if study.as_ref().and_then(|v| v["type"].as_str()) == Some("brand_lift") {
            let rows: Vec<(Option<String>, Option<bool>)> = sqlx::query_as(
                "SELECT p.arm, (f.answers->'study'->>'aware')::boolean FROM participation p JOIN feedback_response f ON f.participation_id = p.id
                 WHERE p.campaign_id = $1 AND p.status IN ('verified','paid')",
            )
            .bind(id)
            .fetch_all(&st.db)
            .await?;
            let n = |a: &str| rows.iter().filter(|r| r.0.as_deref() == Some(a)).count() as i64;
            let y = |a: &str| {
                rows.iter()
                    .filter(|r| r.0.as_deref() == Some(a) && r.1 == Some(true))
                    .count() as i64
            };
            let (ne, nc) = (n("exposed"), n("control"));
            if ne >= 10 && nc >= 10 {
                s.lift.push((
                    domain::study::lift(y("exposed"), ne, y("control"), nc).lift_pts,
                    brand,
                ));
            }
        }
    }
    Ok(s)
}

fn of(v: &[(f64, Uuid)]) -> Option<Stats> {
    cell(v)
}

static CACHE: std::sync::Mutex<Option<(std::time::Instant, Value)>> = std::sync::Mutex::new(None);

/// GET /benchmarks — the index, for anyone signed in. Cached for 10 minutes outside local development.
pub async fn index(State(st): State<AppState>, _a: Authed) -> AppResult<Json<Value>> {
    let cache = st.cfg.env != "dev";
    if cache {
        if let Some((at, v)) = CACHE.lock().unwrap().as_ref() {
            if at.elapsed() < std::time::Duration::from_secs(600) {
                return Ok(Json(v.clone()));
            }
        }
    }
    let v = build_index(&st).await?;
    if cache {
        *CACHE.lock().unwrap() = Some((std::time::Instant::now(), v.clone()));
    }
    Ok(Json(v))
}

async fn build_index(st: &AppState) -> AppResult<Value> {
    let s = samples(st).await?;
    let by_band: Vec<Value> = BANDS
        .iter()
        .map(|b| {
            let v: Vec<(f64, Uuid)> = s
                .deal_by_band
                .iter()
                .filter(|x| x.0 == *b)
                .map(|x| (x.1, x.2))
                .collect();
            json!({ "band": b, "deal_value": rupees(of(&v)) })
        })
        .collect();
    let kinds: Vec<String> = {
        let mut k: Vec<String> = s.cpv.iter().map(|x| x.0.clone()).collect();
        k.sort();
        k.dedup();
        k
    };
    let cpv_by_kind: Vec<Value> = kinds
        .iter()
        .map(|k| {
            let v: Vec<(f64, Uuid)> = s
                .cpv
                .iter()
                .filter(|x| &x.0 == k)
                .map(|x| (x.1, x.2))
                .collect();
            json!({ "kind": k, "cost_per_verified": rupees(of(&v)) })
        })
        .collect();
    let all_cpv: Vec<(f64, Uuid)> = s.cpv.iter().map(|x| (x.1, x.2)).collect();
    let (v1, v1_ok): (i64, i64) = sqlx::query_as("SELECT count(*), count(*) FILTER (WHERE disclosure = 'ok') FROM content_draft WHERE version = 1")
        .fetch_one(&st.db)
        .await?;
    let (closed, kept): (i64, i64) = sqlx::query_as("SELECT count(*) FILTER (WHERE status <> 'live'), count(*) FILTER (WHERE status = 'kept_up') FROM live_post")
        .fetch_one(&st.db)
        .await?;
    let month = chrono::Utc::now().format("%B %Y").to_string();
    Ok(json!({
        "title": format!("Amplivoca India Index — {month}"),
        "creators": { "deal_value_by_band": by_band, "days_to_first_payment": plain(of(&s.days_to_pay).map(|x| Stats { p25: (x.p25 * 10.0).round() / 10.0, median: (x.median * 10.0).round() / 10.0, p75: (x.p75 * 10.0).round() / 10.0, ..x })) },
        "results": { "cost_per_order": rupees(of(&s.cpo)), "cost_per_click": rupees(of(&s.cpc)) },
        "customers": { "cost_per_verified_customer": rupees(of(&all_cpv)), "by_campaign_type": cpv_by_kind, "awareness_lift_pts": plain(of(&s.lift)) },
        "trust": { "ad_label_right_first_time_pct": share(v1_ok as usize, v1 as usize), "posts_kept_up_pct": share(kept as usize, closed as usize),
                   "samples": { "first_drafts": v1, "closed_posts": closed } },
        "method": "Built only from activity on Amplivoca. Money figures are in rupees (25th percentile, median, 75th percentile). A figure is shown only when at least 5 deals or campaigns from at least 3 different brands feed it, so no brand or creator can be identified.",
    }))
}

/// GET /benchmarks/mine — a brand's own medians against the index.
pub async fn mine(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    ctx.require(&["business"])?;
    let s = samples(&st).await?;
    let me = ctx.profile_id;
    let own = |v: &[(f64, Uuid)]| -> Option<f64> {
        let mut x: Vec<f64> = v.iter().filter(|s| s.1 == me).map(|s| s.0).collect();
        if x.is_empty() {
            return None;
        }
        x.sort_by(|a, b| a.partial_cmp(b).unwrap());
        Some(x[x.len() / 2])
    };
    let all_cpv: Vec<(f64, Uuid)> = s.cpv.iter().map(|x| (x.1, x.2)).collect();
    let row = |label: &str, v: &[(f64, Uuid)], money: bool, lower_better: bool| {
        let idx = of(v);
        let mine = own(v);
        let verdict = match (&idx, mine) {
            (Some(i), Some(m)) if lower_better => Some(compare_cost(m, i)),
            (Some(i), Some(m)) => Some(if m >= i.p75 {
                "better than most"
            } else if m >= i.p25 {
                "typical"
            } else {
                "lower than most"
            }),
            _ => None,
        };
        let f = |x: f64| {
            if money {
                (x / 100.0).round()
            } else {
                (x * 10.0).round() / 10.0
            }
        };
        json!({ "metric": label, "yours": mine.map(f), "index": if money { rupees(idx) } else { plain(idx) }, "verdict": verdict })
    };
    Ok(Json(json!({ "rows": [
        row("Cost per order", &s.cpo, true, true),
        row("Cost per click", &s.cpc, true, true),
        row("Cost per verified customer", &all_cpv, true, true),
        row("Awareness lift (points)", &s.lift, false, false),
    ] })))
}
