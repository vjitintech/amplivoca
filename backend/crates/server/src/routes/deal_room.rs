//! Deal Room: shared deal engine (chat, offers, terms, milestones) for both divisions.
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path, Query, State,
    },
    response::Response,
    Json,
};
use chrono::NaiveDate;
use domain::deal::{deal_next, offer_action, DealError};
use futures::{SinkExt, StreamExt};
use jsonwebtoken::{decode, DecodingKey, Validation};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    auth::{AuthCtx, Claims},
    error::{AppError, AppResult},
    state::AppState,
};

impl From<DealError> for AppError {
    fn from(e: DealError) -> Self {
        match e {
            DealError::NotAllowed(m) => AppError::Forbidden(m.into()),
            DealError::Invalid(s, a) => AppError::Conflict(format!(
                "That action ({a}) is not possible while the item is {s}."
            )),
        }
    }
}

pub struct DealRow {
    pub division: String,
    pub source_id: Uuid,
    pub owner: Uuid,
    pub provider: Uuid,
    pub status: String,
    pub terms_version: i32,
}

pub async fn load_deal<'e, E: sqlx::PgExecutor<'e>>(
    ex: E,
    id: Uuid,
    lock: bool,
) -> AppResult<DealRow> {
    let sql = format!(
        "SELECT id, division, source_id, owner_profile, provider_profile, status, terms_version FROM deal WHERE id = $1{}",
        if lock { " FOR UPDATE" } else { "" }
    );
    let r: (Uuid, String, Uuid, Uuid, Uuid, String, i32) =
        sqlx::query_as(&sql).bind(id).fetch_one(ex).await?;
    Ok(DealRow {
        division: r.1,
        source_id: r.2,
        owner: r.3,
        provider: r.4,
        status: r.5,
        terms_version: r.6,
    })
}

pub fn ensure_party(d: &DealRow, profile: Uuid) -> AppResult<()> {
    if d.owner == profile || d.provider == profile {
        Ok(())
    } else {
        Err(AppError::NotFound)
    }
}

async fn title_of(st: &AppState, d: &DealRow) -> AppResult<String> {
    let own: Option<String> = sqlx::query_scalar(
        "SELECT title FROM deal WHERE source_id = $1 AND title IS NOT NULL LIMIT 1",
    )
    .bind(d.source_id)
    .fetch_optional(&st.db)
    .await?
    .flatten();
    if let Some(t) = own {
        return Ok(t);
    }
    let t: Option<String> = if d.division == "a" {
        sqlx::query_scalar(
            "SELECT b.title FROM invitation i JOIN brief b ON b.id = i.brief_id WHERE i.id = $1",
        )
        .bind(d.source_id)
        .fetch_optional(&st.db)
        .await?
    } else {
        sqlx::query_scalar("SELECT title FROM campaign WHERE id = $1")
            .bind(d.source_id)
            .fetch_optional(&st.db)
            .await?
    };
    Ok(t.unwrap_or_else(|| "Deal".into()))
}

async fn party_name(st: &AppState, profile: Uuid) -> AppResult<String> {
    let (name, org): (String, Option<String>) = sqlx::query_as(
        "SELECT a.display_name, o.legal_name FROM role_profile rp JOIN account a ON a.id = rp.account_id
         LEFT JOIN organisation o ON o.owner_profile = rp.id WHERE rp.id = $1",
    )
    .bind(profile)
    .fetch_one(&st.db)
    .await?;
    Ok(org.unwrap_or(name))
}

pub async fn my_deals(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    let ids: Vec<(Uuid,)> = sqlx::query_as("SELECT id FROM deal WHERE owner_profile = $1 OR provider_profile = $1 ORDER BY created_at DESC LIMIT 100")
        .bind(ctx.profile_id)
        .fetch_all(&st.db)
        .await?;
    let mut items = vec![];
    for (id,) in ids {
        let d = load_deal(&st.db, id, false).await?;
        let other = if d.owner == ctx.profile_id {
            d.provider
        } else {
            d.owner
        };
        let last: Option<(String, chrono::DateTime<chrono::Utc>)> =
            sqlx::query_as("SELECT body, created_at FROM message WHERE deal_id = $1 ORDER BY created_at DESC LIMIT 1").bind(id).fetch_optional(&st.db).await?;
        let value: Option<i64> =
            sqlx::query_scalar("SELECT sum(amount)::bigint FROM milestone WHERE deal_id = $1")
                .bind(id)
                .fetch_one(&st.db)
                .await?;
        let offer: Option<i64> = if value.is_none() {
            sqlx::query_scalar("SELECT amount FROM offer WHERE deal_id = $1 AND status = 'open' ORDER BY created_at DESC LIMIT 1")
                .bind(id)
                .fetch_optional(&st.db)
                .await?
        } else {
            None
        };
        items.push(json!({ "id": id, "division": d.division, "status": d.status, "title": title_of(&st, &d).await?, "counterparty": party_name(&st, other).await?,
            "value": value, "offer_value": offer, "last_message": last.map(|(b, at)| json!({ "body": b, "at": at })) }));
    }
    Ok(Json(json!({ "items": items })))
}

pub async fn deal_view(st: &AppState, id: Uuid, viewer: Uuid) -> AppResult<Value> {
    let d = load_deal(&st.db, id, false).await?;
    ensure_party(&d, viewer)?;
    let offers: Vec<(Uuid, Option<Uuid>, Uuid, i64, String, NaiveDate, String, chrono::DateTime<chrono::Utc>)> =
        sqlx::query_as("SELECT id, parent_id, from_profile, amount, scope, due_on, status, created_at FROM offer WHERE deal_id = $1 ORDER BY created_at")
            .bind(id)
            .fetch_all(&st.db)
            .await?;
    let terms: Option<(i32, Uuid, String, String, String, i32, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "SELECT version, offer_id, deliverables, usage_rights, cancellation, review_days, accepted_at FROM terms_version WHERE deal_id = $1 ORDER BY version DESC LIMIT 1",
    )
    .bind(id)
    .fetch_optional(&st.db)
    .await?;
    let milestones: Vec<(Uuid, String, i64, String, String, Option<chrono::DateTime<chrono::Utc>>)> =
        sqlx::query_as("SELECT id, title, amount, acceptance, status, review_deadline FROM milestone WHERE deal_id = $1 ORDER BY created_at")
            .bind(id)
            .fetch_all(&st.db)
            .await?;
    let mut ms = vec![];
    for (mid, t, amt, acc, status, deadline) in milestones {
        let evidence: Vec<(Uuid, String, Option<String>, chrono::DateTime<chrono::Utc>)> =
            sqlx::query_as("SELECT id, description, url, created_at FROM evidence_item WHERE milestone_id = $1 ORDER BY created_at").bind(mid).fetch_all(&st.db).await?;
        let dispute: Option<(Uuid, String, String, String, Option<String>)> =
            sqlx::query_as("SELECT id, rule_ref, reason, status, outcome FROM dispute WHERE milestone_id = $1 ORDER BY created_at DESC LIMIT 1").bind(mid).fetch_optional(&st.db).await?;
        ms.push(json!({ "id": mid, "title": t, "amount": amt, "acceptance": acc, "status": status, "review_deadline": deadline,
            "evidence": evidence.into_iter().map(|(eid, desc, url, at)| json!({ "id": eid, "description": desc, "url": url, "at": at })).collect::<Vec<_>>(),
            "dispute": dispute.map(|(did, r, reason, s, o)| json!({ "id": did, "rule_ref": r, "reason": reason, "status": s, "outcome": o })) }));
    }
    let ratings: Vec<(Uuid, i32, String)> =
        sqlx::query_as("SELECT rater, score, comment FROM rating WHERE deal_id = $1")
            .bind(id)
            .fetch_all(&st.db)
            .await?;
    let (fee, rehire_of): (Option<i32>, Option<Uuid>) =
        sqlx::query_as("SELECT fee_bps, rehire_of FROM deal WHERE id = $1")
            .bind(id)
            .fetch_one(&st.db)
            .await?;
    Ok(json!({
        "fee_bps": fee.unwrap_or(crate::routes::rehire::STANDARD_FEE_BPS), "rehire_of": rehire_of,
        "id": id, "division": d.division, "status": d.status, "title": title_of(st, &d).await?, "terms_version": d.terms_version,
        "you": if d.owner == viewer { "owner" } else { "provider" },
        "owner": { "profile_id": d.owner, "name": party_name(st, d.owner).await? },
        "provider": { "profile_id": d.provider, "name": party_name(st, d.provider).await? },
        "offers": offers.into_iter().map(|(oid, p, f, a, s, due, status, at)| json!({ "id": oid, "parent_id": p, "from_profile": f, "amount": a, "scope": s, "due_on": due, "status": status, "created_at": at })).collect::<Vec<_>>(),
        "terms": terms.map(|(v, o, dl, ur, c, rd, at)| json!({ "version": v, "offer_id": o, "deliverables": dl, "usage_rights": ur, "cancellation": c, "review_days": rd, "accepted_at": at })),
        "milestones": ms,
        "ratings": ratings.into_iter().map(|(r, s, c)| json!({ "rater": r, "score": s, "comment": c })).collect::<Vec<_>>(),
    }))
}

pub async fn get_deal(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
) -> AppResult<Json<Value>> {
    deal_view(&st, id, ctx.profile_id).await.map(Json)
}

#[derive(Deserialize)]
pub struct MsgQ {
    pub after: Option<chrono::DateTime<chrono::Utc>>,
}

pub async fn list_messages(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Query(q): Query<MsgQ>,
) -> AppResult<Json<Value>> {
    let d = load_deal(&st.db, id, false).await?;
    ensure_party(&d, ctx.profile_id)?;
    let rows: Vec<(Uuid, Uuid, String, chrono::DateTime<chrono::Utc>)> = sqlx::query_as(
        "SELECT id, sender, body, created_at FROM message WHERE deal_id = $1 AND ($2::timestamptz IS NULL OR created_at > $2) ORDER BY created_at LIMIT 500",
    )
    .bind(id)
    .bind(q.after)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(
        json!({ "items": rows.into_iter().map(|(mid, s, b, at)| json!({ "id": mid, "sender": s, "body": b, "created_at": at })).collect::<Vec<_>>() }),
    ))
}

#[derive(Deserialize)]
pub struct MsgReq {
    pub body: String,
}

pub async fn post_message(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Json(r): Json<MsgReq>,
) -> AppResult<Json<Value>> {
    let d = load_deal(&st.db, id, false).await?;
    ensure_party(&d, ctx.profile_id)?;
    let body = r.body.trim();
    if body.is_empty() || body.chars().count() > 4000 {
        return Err(AppError::Unprocessable(
            "Messages must be 1 to 4,000 characters.".into(),
        ));
    }
    // T28: contact details stay hidden until the first payment is held in escrow.
    let held: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM milestone WHERE deal_id = $1 AND status IN ('funded','submitted','approved','released','disputed'))",
    )
    .bind(id)
    .fetch_one(&st.db)
    .await?;
    let (masked, hidden) = if held {
        (body.to_string(), false)
    } else {
        domain::contact::mask(body)
    };
    let body = masked.as_str();
    let mid = Uuid::now_v7();
    let at: chrono::DateTime<chrono::Utc> = sqlx::query_scalar(
        "INSERT INTO message (id, deal_id, sender, body) VALUES ($1,$2,$3,$4) RETURNING created_at",
    )
    .bind(mid)
    .bind(id)
    .bind(ctx.profile_id)
    .bind(body)
    .fetch_one(&st.db)
    .await?;
    let m = json!({ "id": mid, "sender": ctx.profile_id, "body": body, "created_at": at });
    st.hub.publish(id, "message.created", m.clone());
    let mut out = m;
    out["contact_hidden"] = json!(hidden);
    Ok(Json(out))
}

#[derive(Deserialize)]
pub struct OfferReq {
    pub amount: i64,
    pub scope: String,
    pub due_on: NaiveDate,
}

fn validate_offer(r: &OfferReq) -> AppResult<()> {
    if r.amount <= 0 {
        return Err(AppError::Unprocessable(
            "Offer amount must be greater than zero.".into(),
        ));
    }
    if r.scope.trim().len() < 10 {
        return Err(AppError::Unprocessable(
            "Describe the scope in at least 10 characters.".into(),
        ));
    }
    if r.due_on < chrono::Utc::now().date_naive() {
        return Err(AppError::Unprocessable(
            "Due date cannot be in the past.".into(),
        ));
    }
    Ok(())
}

async fn insert_offer(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    deal: Uuid,
    parent: Option<Uuid>,
    from: Uuid,
    r: &OfferReq,
) -> AppResult<Uuid> {
    // Only one open offer at a time: earlier open offers are superseded.
    sqlx::query("UPDATE offer SET status = 'superseded' WHERE deal_id = $1 AND status = 'open'")
        .bind(deal)
        .execute(&mut **tx)
        .await?;
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO offer (id, deal_id, parent_id, from_profile, amount, scope, due_on) VALUES ($1,$2,$3,$4,$5,$6,$7)")
        .bind(id)
        .bind(deal)
        .bind(parent)
        .bind(from)
        .bind(r.amount)
        .bind(r.scope.trim())
        .bind(r.due_on)
        .execute(&mut **tx)
        .await?;
    Ok(id)
}

fn negotiable(status: &str) -> AppResult<()> {
    if matches!(
        status,
        "negotiating" | "terms_agreed" | "funded" | "in_progress"
    ) {
        Ok(())
    } else {
        Err(AppError::Conflict(format!(
            "Offers cannot be made while the deal is {status}."
        )))
    }
}

pub async fn make_offer(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(id): Path<Uuid>,
    Json(r): Json<OfferReq>,
) -> AppResult<Json<Value>> {
    validate_offer(&r)?;
    let mut tx = st.db.begin().await?;
    let d = load_deal(&mut *tx, id, true).await?;
    ensure_party(&d, ctx.profile_id)?;
    negotiable(&d.status)?;
    let oid = insert_offer(&mut tx, id, None, ctx.profile_id, &r).await?;
    tx.commit().await?;
    st.hub
        .publish(id, "offer.created", json!({ "offer_id": oid }));
    crate::routes::notifications::deal_other(
        &st,
        id,
        ctx.profile_id,
        "offer",
        "New offer from {other}",
        "Review the amount, scope and date in the Deal Room.",
    )
    .await;
    deal_view(&st, id, ctx.profile_id).await.map(Json)
}

async fn load_offer(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    oid: Uuid,
) -> AppResult<(Uuid, Uuid, String, i64, String)> {
    Ok(sqlx::query_as(
        "SELECT deal_id, from_profile, status, amount, scope FROM offer WHERE id = $1 FOR UPDATE",
    )
    .bind(oid)
    .fetch_one(&mut **tx)
    .await?)
}

pub async fn counter_offer(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(oid): Path<Uuid>,
    Json(r): Json<OfferReq>,
) -> AppResult<Json<Value>> {
    validate_offer(&r)?;
    let mut tx = st.db.begin().await?;
    let (deal_id, from, status, _, _) = load_offer(&mut tx, oid).await?;
    let d = load_deal(&mut *tx, deal_id, true).await?;
    ensure_party(&d, ctx.profile_id)?;
    let next = offer_action(&status, from == ctx.profile_id, "counter")?;
    sqlx::query("UPDATE offer SET status = $2 WHERE id = $1")
        .bind(oid)
        .bind(next)
        .execute(&mut *tx)
        .await?;
    insert_offer(&mut tx, deal_id, Some(oid), ctx.profile_id, &r).await?;
    tx.commit().await?;
    st.hub.publish(
        deal_id,
        "offer.updated",
        json!({ "offer_id": oid, "status": next }),
    );
    crate::routes::notifications::deal_other(
        &st,
        deal_id,
        ctx.profile_id,
        "offer",
        if next == "countered" {
            "{other} sent a counter-offer"
        } else {
            "{other} declined your offer"
        },
        "Open the Deal Room to respond.",
    )
    .await;
    deal_view(&st, deal_id, ctx.profile_id).await.map(Json)
}

pub async fn reject_offer(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(oid): Path<Uuid>,
) -> AppResult<Json<Value>> {
    let mut tx = st.db.begin().await?;
    let (deal_id, from, status, _, _) = load_offer(&mut tx, oid).await?;
    let d = load_deal(&mut *tx, deal_id, true).await?;
    ensure_party(&d, ctx.profile_id)?;
    let next = offer_action(&status, from == ctx.profile_id, "reject")?;
    sqlx::query("UPDATE offer SET status = $2 WHERE id = $1")
        .bind(oid)
        .bind(next)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    st.hub.publish(
        deal_id,
        "offer.updated",
        json!({ "offer_id": oid, "status": next }),
    );
    crate::routes::notifications::deal_other(
        &st,
        deal_id,
        ctx.profile_id,
        "offer",
        if next == "countered" {
            "{other} sent a counter-offer"
        } else {
            "{other} declined your offer"
        },
        "Open the Deal Room to respond.",
    )
    .await;
    deal_view(&st, deal_id, ctx.profile_id).await.map(Json)
}

#[derive(Deserialize)]
pub struct AcceptReq {
    pub deliverables: String,
    #[serde(default)]
    pub usage_rights: String,
    pub review_days: Option<i32>,
}

pub async fn accept_offer(
    State(st): State<AppState>,
    ctx: AuthCtx,
    Path(oid): Path<Uuid>,
    Json(r): Json<AcceptReq>,
) -> AppResult<Json<Value>> {
    if r.deliverables.trim().len() < 10 {
        return Err(AppError::Unprocessable(
            "List the agreed deliverables (at least 10 characters).".into(),
        ));
    }
    let review_days = r.review_days.unwrap_or(5);
    if !(1..=30).contains(&review_days) {
        return Err(AppError::Unprocessable(
            "Review window must be 1 to 30 days.".into(),
        ));
    }
    let mut tx = st.db.begin().await?;
    let (deal_id, from, status, amount, scope) = load_offer(&mut tx, oid).await?;
    let d = load_deal(&mut *tx, deal_id, true).await?;
    ensure_party(&d, ctx.profile_id)?;
    let next = offer_action(&status, from == ctx.profile_id, "accept")?;
    let deal_status = deal_next(&d.status, "offer_accepted")?;
    sqlx::query("UPDATE offer SET status = $2 WHERE id = $1")
        .bind(oid)
        .bind(next)
        .execute(&mut *tx)
        .await?;
    let version = d.terms_version + 1;
    sqlx::query("INSERT INTO terms_version (deal_id, version, offer_id, deliverables, usage_rights, review_days) VALUES ($1,$2,$3,$4,$5,$6)")
        .bind(deal_id)
        .bind(version)
        .bind(oid)
        .bind(r.deliverables.trim())
        .bind(r.usage_rights.trim())
        .bind(review_days)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE deal SET status = $2, terms_version = $3 WHERE id = $1")
        .bind(deal_id)
        .bind(deal_status)
        .bind(version)
        .execute(&mut *tx)
        .await?;
    // Each accepted offer becomes a payable milestone, tied to the agreed deliverables.
    sqlx::query(
        "INSERT INTO milestone (id, deal_id, title, amount, acceptance) VALUES ($1,$2,$3,$4,$5)",
    )
    .bind(Uuid::now_v7())
    .bind(deal_id)
    .bind(scope.chars().take(120).collect::<String>())
    .bind(amount)
    .bind(r.deliverables.trim())
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    st.hub.publish(
        deal_id,
        "deal.status_changed",
        json!({ "from": d.status, "to": deal_status, "terms_version": version }),
    );
    crate::routes::notifications::deal_other(
        &st,
        deal_id,
        ctx.profile_id,
        "terms",
        "Terms agreed with {other}",
        "The milestones are set. The brand funds the first one to start the work.",
    )
    .await;
    deal_view(&st, deal_id, ctx.profile_id).await.map(Json)
}

#[derive(Deserialize)]
pub struct WsQ {
    pub token: String,
    pub deal: Uuid,
}

/// WebSocket for live Deal Room events. Browsers cannot set headers on WebSocket, so the access token comes as a query param.
pub async fn ws(
    State(st): State<AppState>,
    Query(q): Query<WsQ>,
    up: WebSocketUpgrade,
) -> AppResult<Response> {
    let claims = decode::<Claims>(
        &q.token,
        &DecodingKey::from_secret(st.cfg.jwt_secret.as_bytes()),
        &Validation::default(),
    )
    .map_err(|_| AppError::Unauthorized)?;
    let d = load_deal(&st.db, q.deal, false).await?;
    let mine: Vec<(Uuid,)> = sqlx::query_as("SELECT id FROM role_profile WHERE account_id = $1")
        .bind(claims.claims.sub)
        .fetch_all(&st.db)
        .await?;
    if !mine.iter().any(|(p,)| *p == d.owner || *p == d.provider) {
        return Err(AppError::NotFound);
    }
    let rx = st.hub.subscribe(q.deal);
    Ok(up.on_upgrade(move |socket| pump(socket, rx)))
}

async fn pump(socket: WebSocket, mut rx: tokio::sync::broadcast::Receiver<Value>) {
    let (mut tx, mut inbound) = socket.split();
    let _ = tx
        .send(Message::Text(json!({ "type": "ready" }).to_string().into()))
        .await;
    loop {
        tokio::select! {
            ev = rx.recv() => match ev {
                Ok(v) => if tx.send(Message::Text(v.to_string().into())).await.is_err() { break },
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            },
            msg = inbound.next() => match msg {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                _ => {}
            }
        }
    }
}
