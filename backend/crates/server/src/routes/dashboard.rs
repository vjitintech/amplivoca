//! Role-aware dashboard: real figures, next actions and setup progress.
use axum::{extract::State, Json};
use serde_json::{json, Value};

use crate::{auth::AuthCtx, error::AppResult, state::AppState};

async fn count(st: &AppState, sql: &str, p: uuid::Uuid) -> AppResult<i64> {
    Ok(sqlx::query_scalar(sql).bind(p).fetch_one(&st.db).await?)
}

async fn money(st: &AppState, account: String) -> AppResult<i64> {
    let v: Option<i64> = sqlx::query_scalar(
        "SELECT (sum(credit) - sum(debit))::bigint FROM ledger_entry WHERE account = $1",
    )
    .bind(account)
    .fetch_one(&st.db)
    .await?;
    Ok(v.unwrap_or(0))
}

fn pl(n: i64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn stat(label: &str, value: i64, kind: &str) -> Value {
    json!({ "label": label, "value": value, "kind": kind })
}
fn action(label: String, href: &str, n: i64) -> Option<Value> {
    (n > 0).then(|| json!({ "label": label, "href": href, "count": n }))
}
fn step(label: &str, href: &str, done: bool) -> Value {
    json!({ "label": label, "href": href, "done": done })
}

pub async fn dashboard(State(st): State<AppState>, ctx: AuthCtx) -> AppResult<Json<Value>> {
    let p = ctx.profile_id;
    let approved = ctx.verification == "approved";
    let (stats, actions, setup) = match ctx.role.as_str() {
        "business" => {
            // One round trip for every figure on the brand dashboard.
            #[allow(clippy::type_complexity)]
            let (org, briefs, deals, camps, review, to_fund, apps, offers, any_campaign, any_brief, spent): (
                i64, i64, i64, i64, i64, i64, i64, i64, i64, i64, Option<i64>,
            ) = sqlx::query_as(
                "SELECT
                   (SELECT count(*) FROM organisation WHERE owner_profile = $1),
                   (SELECT count(*) FROM brief WHERE owner_profile = $1 AND status = 'open'),
                   (SELECT count(*) FROM deal WHERE owner_profile = $1 AND status NOT IN ('completed','cancelled')),
                   (SELECT count(*) FROM campaign WHERE owner_profile = $1 AND status IN ('published','lead_selected','recruiting','live')),
                   (SELECT count(*) FROM milestone m JOIN deal d ON d.id = m.deal_id WHERE d.owner_profile = $1 AND m.status = 'submitted'),
                   (SELECT count(*) FROM milestone m JOIN deal d ON d.id = m.deal_id WHERE d.owner_profile = $1 AND m.status = 'pending'),
                   (SELECT count(*) FROM lead_application la JOIN campaign c ON c.id = la.campaign_id WHERE c.owner_profile = $1 AND c.status = 'published' AND la.status = 'applied'),
                   (SELECT count(*) FROM offer o JOIN deal d ON d.id = o.deal_id WHERE d.owner_profile = $1 AND o.status = 'open' AND o.from_profile <> $1),
                   (SELECT count(*) FROM campaign WHERE owner_profile = $1),
                   (SELECT count(*) FROM brief WHERE owner_profile = $1),
                   (SELECT sum(e.credit)::bigint FROM ledger_entry e WHERE e.account LIKE 'payable:%' AND e.txn_id IN (
                      SELECT t.id FROM ledger_txn t WHERE t.reference IN (SELECT 'milestone:' || m.id FROM milestone m JOIN deal d ON d.id = m.deal_id WHERE d.owner_profile = $1)
                      OR t.reference IN (SELECT 'participation:' || x.id FROM participation x JOIN campaign c ON c.id = x.campaign_id WHERE c.owner_profile = $1)))",
            )
            .bind(p)
            .fetch_one(&st.db)
            .await?;
            (
                vec![
                    stat("Open briefs", briefs, "count"),
                    stat("Active deals", deals, "count"),
                    stat("Active campaigns", camps, "count"),
                    stat("Paid to partners", spent.unwrap_or(0), "money"),
                ],
                vec![
                    action(
                        format!("{} to review", pl(review, "delivery", "deliveries")),
                        "/deals",
                        review,
                    ),
                    action(
                        format!("{} awaiting your reply", pl(offers, "offer", "offers")),
                        "/deals",
                        offers,
                    ),
                    action(
                        format!("{} to fund", pl(to_fund, "milestone", "milestones")),
                        "/deals",
                        to_fund,
                    ),
                    {
                        let next: Option<chrono::NaiveDate> = sqlx::query_scalar(
                            "SELECT next_check_on FROM organisation WHERE owner_profile = $1",
                        )
                        .bind(p)
                        .fetch_optional(&st.db)
                        .await?
                        .flatten();
                        match (
                            domain::brand_checks::recheck_state(
                                next,
                                chrono::Utc::now().date_naive(),
                            ),
                            next,
                        ) {
                            ("overdue", Some(d)) => action(
                                format!(
                                    "Re-verification overdue since {} — new briefs paused",
                                    d.format("%-d %b %Y")
                                ),
                                "/organisation",
                                1,
                            ),
                            ("due_soon", Some(d)) => action(
                                format!("Re-verification due on {}", d.format("%-d %b %Y")),
                                "/organisation",
                                1,
                            ),
                            _ => None,
                        }
                    },
                    action(
                        format!(
                            "{} to review",
                            pl(apps, "lead application", "lead applications")
                        ),
                        "/campaigns",
                        apps,
                    ),
                ],
                vec![
                    step("Register your organisation", "/organisation", org > 0),
                    step("Get verified", "/organisation", approved),
                    step("Publish your first brief", "/briefs/new", any_brief > 0),
                    step("Launch a campaign", "/campaigns/new", any_campaign > 0),
                ],
            )
        }
        "creator" => {
            let has = count(
                &st,
                "SELECT count(*) FROM creator_profile WHERE profile_id = $1",
                p,
            )
            .await?;
            let socials = count(
                &st,
                "SELECT count(*) FROM social_account WHERE profile_id = $1",
                p,
            )
            .await?;
            let inv = count(
                &st,
                "SELECT count(*) FROM invitation WHERE creator_profile = $1 AND status = 'sent'",
                p,
            )
            .await?;
            let deals = count(&st, "SELECT count(*) FROM deal WHERE provider_profile = $1 AND status NOT IN ('completed','cancelled')", p).await?;
            let deliver = count(&st, "SELECT count(*) FROM milestone m JOIN deal d ON d.id = m.deal_id WHERE d.provider_profile = $1 AND m.status = 'funded'", p).await?;
            let done = count(
                &st,
                "SELECT count(*) FROM deal WHERE provider_profile = $1 AND status = 'completed'",
                p,
            )
            .await?;
            (
                vec![
                    stat("Invitations", inv, "count"),
                    stat("Active deals", deals, "count"),
                    stat("Completed", done, "count"),
                    stat("Earned", money(&st, format!("payable:{p}")).await?, "money"),
                ],
                vec![
                    action(
                        format!("{} waiting", pl(inv, "invitation", "invitations")),
                        "/invitations",
                        inv,
                    ),
                    action(
                        format!(
                            "{} to deliver",
                            pl(deliver, "funded milestone", "funded milestones")
                        ),
                        "/deals",
                        deliver,
                    ),
                ],
                vec![
                    step("Complete your creator profile", "/profile", has > 0),
                    step("Add a social account", "/profile", socials > 0),
                    step("Get verified", "/profile", approved),
                ],
            )
        }
        "lead" => {
            let has = count(
                &st,
                "SELECT count(*) FROM lead_profile WHERE profile_id = $1",
                p,
            )
            .await?;
            let open = count(&st, "SELECT count(*) FROM campaign WHERE status = 'published' AND NOT EXISTS (SELECT 1 FROM lead_application la WHERE la.campaign_id = campaign.id AND la.lead_profile = $1)", p).await?;
            let mine = count(&st, "SELECT count(*) FROM campaign WHERE lead_profile = $1 AND status NOT IN ('closed','cancelled')", p).await?;
            let verify = count(&st, "SELECT count(*) FROM participation x JOIN campaign c ON c.id = x.campaign_id WHERE c.lead_profile = $1 AND x.status IN ('submitted','flagged')", p).await?;
            let applied = count(
                &st,
                "SELECT count(*) FROM lead_application WHERE lead_profile = $1",
                p,
            )
            .await?;
            (
                vec![
                    stat("Open campaigns", open, "count"),
                    stat("Campaigns you lead", mine, "count"),
                    stat("Submissions to verify", verify, "count"),
                    stat("Earned", money(&st, format!("payable:{p}")).await?, "money"),
                ],
                vec![
                    action(
                        format!("{} to verify", pl(verify, "submission", "submissions")),
                        "/campaigns",
                        verify,
                    ),
                    action(
                        format!(
                            "{} open for applications",
                            pl(open, "campaign", "campaigns")
                        ),
                        "/campaigns",
                        open,
                    ),
                ],
                vec![
                    step("Describe your coverage and capacity", "/profile", has > 0),
                    step("Apply to a campaign", "/campaigns", applied > 0),
                ],
            )
        }
        "participant" => {
            let has = count(
                &st,
                "SELECT count(*) FROM participant_profile WHERE profile_id = $1",
                p,
            )
            .await?;
            let done = count(&st, "SELECT count(*) FROM participation WHERE participant_profile = $1 AND status = 'paid'", p).await?;
            let doing = count(&st, "SELECT count(*) FROM participation WHERE participant_profile = $1 AND status IN ('enrolled','consented')", p).await?;
            let joined = count(
                &st,
                "SELECT count(*) FROM participation WHERE participant_profile = $1",
                p,
            )
            .await?;
            (
                vec![
                    stat("In progress", doing, "count"),
                    stat("Completed & paid", done, "count"),
                    stat("Earned", money(&st, format!("payable:{p}")).await?, "money"),
                ],
                vec![action(
                    format!("{} in progress", pl(doing, "task", "tasks")),
                    "/tasks",
                    doing,
                )],
                vec![
                    step("Add your city, languages and devices", "/profile", has > 0),
                    step("Join your first task", "/tasks", joined > 0),
                ],
            )
        }
        _ => {
            let pend: i64 = sqlx::query_scalar(
                "SELECT count(*) FROM verification_case WHERE status = 'pending'",
            )
            .fetch_one(&st.db)
            .await?;
            let disp: i64 =
                sqlx::query_scalar("SELECT count(*) FROM dispute WHERE status = 'open'")
                    .fetch_one(&st.db)
                    .await?;
            let gmv: Option<i64> = sqlx::query_scalar(
                "SELECT sum(debit)::bigint FROM ledger_entry WHERE account = 'partner:clearing'",
            )
            .fetch_one(&st.db)
            .await?;
            let fees = money(&st, "platform:fees".into()).await?;
            (
                vec![
                    stat("Pending verifications", pend, "count"),
                    stat("Open disputes", disp, "count"),
                    stat("Collected via partner", gmv.unwrap_or(0), "money"),
                    stat("Platform fees", fees, "money"),
                ],
                vec![
                    action(
                        format!("{} to review", pl(pend, "verification", "verifications")),
                        "/admin",
                        pend,
                    ),
                    action(
                        format!("{} to decide", pl(disp, "dispute", "disputes")),
                        "/admin/disputes",
                        disp,
                    ),
                ],
                vec![],
            )
        }
    };
    Ok(Json(
        json!({ "role": ctx.role, "verification_status": ctx.verification, "stats": stats, "actions": actions.into_iter().flatten().collect::<Vec<_>>(), "setup": setup }),
    ))
}
