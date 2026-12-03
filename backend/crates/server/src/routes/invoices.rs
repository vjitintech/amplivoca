//! T32: GST tax invoices and spend/earnings reports.
//! When a milestone is settled, the payer gets a tax invoice for the platform fee actually earned
//! (with CGST+SGST or IGST) and the payee gets a payout statement. Both are numbered per financial year.
use axum::{
    extract::{Path, Query, State},
    http::header,
    response::{IntoResponse, Response},
    Json,
};
use chrono::{Datelike, NaiveDate};
use domain::gst;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::{
    auth::AuthCtx,
    error::{AppError, AppResult},
    state::AppState,
};

pub struct Supplier {
    pub name: String,
    pub gstin: Option<String>,
    pub state: String,
    pub address: String,
}

pub fn supplier() -> Supplier {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
    Supplier {
        name: env("PLATFORM_LEGAL_NAME").unwrap_or_else(|| "Amplivoca".into()),
        gstin: env("PLATFORM_GSTIN"),
        state: env("PLATFORM_STATE").unwrap_or_else(|| "36".into()),
        address: env("PLATFORM_ADDRESS").unwrap_or_else(|| "Hyderabad, Telangana".into()),
    }
}

async fn next_number(
    tx: &mut Transaction<'_, Postgres>,
    prefix: &str,
    today: NaiveDate,
) -> AppResult<String> {
    let fy = gst::financial_year(today);
    let seq: i64 = sqlx::query_scalar(
        "INSERT INTO invoice_seq (series, last) VALUES ($1, 1)
         ON CONFLICT (series) DO UPDATE SET last = invoice_seq.last + 1 RETURNING last",
    )
    .bind(format!("{prefix}:{fy}"))
    .fetch_one(&mut **tx)
    .await?;
    Ok(gst::number(prefix, &fy, seq))
}

async fn party(
    tx: &mut Transaction<'_, Postgres>,
    profile: Uuid,
) -> AppResult<(String, Option<String>)> {
    let r: Option<(String, Option<String>)> = sqlx::query_as(
        "SELECT COALESCE(o.legal_name, a.display_name), o.gstin
         FROM role_profile rp JOIN account a ON a.id = rp.account_id
         LEFT JOIN organisation o ON o.owner_profile = rp.id WHERE rp.id = $1",
    )
    .bind(profile)
    .fetch_optional(&mut **tx)
    .await?;
    r.ok_or(AppError::NotFound)
}

/// Called inside the settlement transaction. Idempotent per milestone.
#[allow(clippy::too_many_arguments)]
pub async fn issue_for_settlement(
    tx: &mut Transaction<'_, Postgres>,
    deal: Uuid,
    milestone: Uuid,
    owner: Uuid,
    provider: Uuid,
    to_provider: i64,
    fee: i64,
    gst_amount: i64,
) -> AppResult<()> {
    if to_provider == 0 && fee == 0 {
        return Ok(()); // full refund: nothing was supplied, so nothing is invoiced
    }
    let title: String = sqlx::query_scalar(
        "SELECT COALESCE(d.title, m.title) FROM milestone m JOIN deal d ON d.id = m.deal_id WHERE m.id = $1",
    )
    .bind(milestone)
    .fetch_one(&mut **tx)
    .await?;
    let today = chrono::Utc::now().date_naive();
    let s = supplier();
    if fee > 0 {
        let (name, gstin) = party(tx, owner).await?;
        let buyer_state = gstin.as_deref().and_then(gst::state_of_gstin);
        let sp = gst::split(gst_amount, &s.state, buyer_state);
        let pos = buyer_state.unwrap_or(&s.state);
        let number = next_number(tx, "AMP", today).await?;
        sqlx::query(
            "INSERT INTO invoice (id, number, kind, profile_id, deal_id, milestone_id, description, work_value, taxable, cgst, sgst, igst, total, party_name, party_gstin, place_of_supply)
             VALUES ($1,$2,'tax_invoice',$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15) ON CONFLICT (milestone_id, kind) DO NOTHING",
        )
        .bind(Uuid::now_v7())
        .bind(&number)
        .bind(owner)
        .bind(deal)
        .bind(milestone)
        .bind(format!("Platform service fee — {title}"))
        .bind(to_provider)
        .bind(fee)
        .bind(sp.cgst)
        .bind(sp.sgst)
        .bind(sp.igst)
        .bind(fee + gst_amount)
        .bind(&name)
        .bind(&gstin)
        .bind(format!("{pos}-{}", gst::state_name(pos).unwrap_or("")))
        .execute(&mut **tx)
        .await?;
    }
    if to_provider > 0 {
        let (name, gstin) = party(tx, provider).await?;
        let number = next_number(tx, "AMPPS", today).await?;
        sqlx::query(
            "INSERT INTO invoice (id, number, kind, profile_id, deal_id, milestone_id, description, work_value, taxable, total, party_name, party_gstin)
             VALUES ($1,$2,'payout_statement',$3,$4,$5,$6,$7,0,$7,$8,$9) ON CONFLICT (milestone_id, kind) DO NOTHING",
        )
        .bind(Uuid::now_v7())
        .bind(&number)
        .bind(provider)
        .bind(deal)
        .bind(milestone)
        .bind(format!("Payout for — {title}"))
        .bind(to_provider)
        .bind(&name)
        .bind(&gstin)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

type InvRow = (
    Uuid,
    String,
    String,
    Uuid,
    Uuid,
    String,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    String,
    Option<String>,
    Option<String>,
    chrono::DateTime<chrono::Utc>,
);
const COLS: &str = "id, number, kind, profile_id, deal_id, description, work_value, taxable, cgst, sgst, igst, total, party_name, party_gstin, place_of_supply, issued_at";

fn inv_json(r: InvRow, full: bool) -> Value {
    let (
        id,
        number,
        kind,
        _profile,
        deal,
        desc,
        work,
        taxable,
        cgst,
        sgst,
        igst,
        total,
        name,
        gstin,
        pos,
        at,
    ) = r;
    let mut v = json!({
        "id": id, "number": number, "kind": kind, "deal_id": deal, "description": desc, "work_value": work,
        "taxable": taxable, "cgst": cgst, "sgst": sgst, "igst": igst, "gst": cgst + sgst + igst, "total": total,
        "party_name": name, "party_gstin": gstin, "place_of_supply": pos, "issued_at": at,
    });
    if full {
        let s = supplier();
        v["sac"] = json!(gst::SAC);
        v["total_in_words"] = json!(gst::in_words(total));
        v["supplier"] = json!({ "name": s.name, "gstin": s.gstin, "address": s.address,
            "state": format!("{}-{}", s.state, gst::state_name(&s.state).unwrap_or("")) });
        v["specimen"] = json!(s.gstin.is_none());
    }
    v
}

#[derive(Deserialize)]
pub struct ListQ {
    pub kind: Option<String>,
}

pub async fn list(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Query(q): Query<ListQ>,
) -> AppResult<Json<Value>> {
    let rows: Vec<InvRow> = sqlx::query_as(&format!(
        "SELECT {COLS} FROM invoice WHERE profile_id = $1 AND ($2::text IS NULL OR kind = $2) ORDER BY issued_at DESC LIMIT 500"
    ))
    .bind(ctx.profile_id)
    .bind(&q.kind)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(
        json!({ "items": rows.into_iter().map(|r| inv_json(r, false)).collect::<Vec<_>>() }),
    ))
}

pub async fn get(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let r: Option<InvRow> = sqlx::query_as(&format!("SELECT {COLS} FROM invoice WHERE id = $1"))
        .bind(id)
        .fetch_optional(&st.db)
        .await?;
    let r = r.ok_or(AppError::NotFound)?;
    if r.3 != ctx.profile_id && ctx.role != "admin" {
        return Err(AppError::NotFound);
    }
    Ok(Json(inv_json(r, true)))
}

#[derive(Deserialize)]
pub struct ReportQ {
    pub from: Option<String>, // YYYY-MM
    pub to: Option<String>,
    pub format: Option<String>,
}

fn month_start(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(&format!("{s}-01"), "%Y-%m-%d").ok()
}

fn rupees(p: i64) -> String {
    format!("{}.{:02}", p / 100, p % 100)
}

/// Monthly spend (payers) or earnings (payees), from issued invoices and statements. `format=csv` downloads it.
pub async fn report(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Query(q): Query<ReportQ>,
) -> AppResult<Response> {
    let today = chrono::Utc::now().date_naive();
    let fy_start = NaiveDate::from_ymd_opt(
        if today.month() >= 4 {
            today.year()
        } else {
            today.year() - 1
        },
        4,
        1,
    )
    .unwrap();
    let from = match q.from.as_deref() {
        Some(s) => month_start(s)
            .ok_or_else(|| AppError::Unprocessable("Use YYYY-MM for 'from'.".into()))?,
        None => fy_start,
    };
    let to = match q.to.as_deref() {
        Some(s) => {
            month_start(s).ok_or_else(|| AppError::Unprocessable("Use YYYY-MM for 'to'.".into()))?
        }
        None => NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap(),
    };
    if to < from {
        return Err(AppError::Unprocessable(
            "'to' must not be before 'from'.".into(),
        ));
    }
    let payer = matches!(ctx.role.as_str(), "business");
    let kind = if payer {
        "tax_invoice"
    } else {
        "payout_statement"
    };
    let rows: Vec<(String, i64, i64, i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT to_char(date_trunc('month', issued_at AT TIME ZONE 'Asia/Kolkata'), 'YYYY-MM'), count(*), COALESCE(sum(work_value),0)::bigint,
                COALESCE(sum(taxable),0)::bigint, COALESCE(sum(cgst + sgst),0)::bigint, COALESCE(sum(igst),0)::bigint, COALESCE(sum(CASE WHEN kind = 'tax_invoice' THEN work_value + total ELSE total END),0)::bigint
         FROM invoice WHERE profile_id = $1 AND kind = $2
           AND (issued_at AT TIME ZONE 'Asia/Kolkata') >= $3 AND (issued_at AT TIME ZONE 'Asia/Kolkata') < ($4::date + interval '1 month')
         GROUP BY 1 ORDER BY 1",
    )
    .bind(ctx.profile_id)
    .bind(kind)
    .bind(from)
    .bind(to)
    .fetch_all(&st.db)
    .await?;
    let sum =
        |f: fn(&(String, i64, i64, i64, i64, i64, i64)) -> i64| rows.iter().map(f).sum::<i64>();
    let totals = (
        sum(|r| r.1),
        sum(|r| r.2),
        sum(|r| r.3),
        sum(|r| r.4),
        sum(|r| r.5),
        sum(|r| r.6),
    );
    if q.format.as_deref() == Some("csv") {
        let mut csv = if payer {
            String::from("Month,Payments,Paid to creators and leads (INR),Platform fee (INR),CGST+SGST (INR),IGST (INR),Total spend (INR)\n")
        } else {
            String::from("Month,Payouts,Earnings (INR)\n")
        };
        for r in rows.iter().chain(std::iter::once(&(
            "Total".to_string(),
            totals.0,
            totals.1,
            totals.2,
            totals.3,
            totals.4,
            totals.5,
        ))) {
            if payer {
                csv.push_str(&format!(
                    "{},{},{},{},{},{},{}\n",
                    r.0,
                    r.1,
                    rupees(r.2),
                    rupees(r.3),
                    rupees(r.4),
                    rupees(r.5),
                    rupees(r.6)
                ));
            } else {
                csv.push_str(&format!("{},{},{}\n", r.0, r.1, rupees(r.2)));
            }
        }
        let file = format!(
            "amplivoca-{}-{}-to-{}.csv",
            if payer { "spend" } else { "earnings" },
            from.format("%Y-%m"),
            to.format("%Y-%m")
        );
        return Ok((
            [
                (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
                (
                    header::CONTENT_DISPOSITION,
                    format!("attachment; filename=\"{file}\""),
                ),
                (header::CACHE_CONTROL, "no-store".to_string()),
            ],
            csv,
        )
            .into_response());
    }
    let month = |r: &(String, i64, i64, i64, i64, i64, i64)| json!({ "month": r.0, "count": r.1, "work_value": r.2, "platform_fee": r.3, "cgst_sgst": r.4, "igst": r.5, "total": r.6 });
    Ok(Json(json!({
        "view": if payer { "spend" } else { "earnings" },
        "from": from.format("%Y-%m").to_string(), "to": to.format("%Y-%m").to_string(),
        "months": rows.iter().map(month).collect::<Vec<_>>(),
        "totals": { "count": totals.0, "work_value": totals.1, "platform_fee": totals.2, "cgst_sgst": totals.3, "igst": totals.4, "total": totals.5 },
    }))
    .into_response())
}
