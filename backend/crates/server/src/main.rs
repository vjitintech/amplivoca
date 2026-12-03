// SQL row tuples are intentionally inline next to their queries.
#![allow(clippy::type_complexity)]
mod audit;
mod auth;
mod error;
mod limits;
mod realtime;
mod routes;
mod state;

use std::{net::SocketAddr, sync::Arc};

use axum::{
    http::{header, HeaderValue, Method},
    routing::{get, post, put},
    Router,
};
use sqlx::postgres::PgPoolOptions;
use tower_http::{cors::CorsLayer, set_header::SetResponseHeaderLayer, trace::TraceLayer};

use state::{AppState, Config};

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/health", get(routes::health::health))
        .route("/fees/preview", get(routes::health::fee_preview))
        .route("/auth/otp/request", post(routes::identity::otp_request))
        .route("/auth/otp/verify", post(routes::identity::otp_verify))
        .route("/auth/refresh", post(routes::identity::refresh))
        .route(
            "/me",
            get(routes::identity::me).put(routes::identity::rename),
        )
        .route("/me/active", get(routes::identity::active))
        .route("/meta/categories", get(routes::profiles::categories))
        .route(
            "/creators/me",
            get(routes::profiles::get_my_creator).put(routes::profiles::put_creator),
        )
        .route("/creators/me/socials", post(routes::profiles::add_social))
        .route("/creators/{id}", get(routes::profiles::get_creator))
        .route("/ai/suggest-tags", post(routes::profiles::suggest_tags))
        .route(
            "/leads/me",
            get(routes::profiles::get_my_lead).put(routes::profiles::put_lead),
        )
        .route(
            "/participants/me",
            get(routes::profiles::get_my_participant).put(routes::profiles::put_participant),
        )
        .route("/me/profiles", post(routes::identity::add_profile))
        .route("/organisations", post(routes::verification::register_org))
        .route("/organisations/mine", get(routes::verification::my_org))
        .route("/verification/request", post(routes::verification::request_review))
        .route("/admin/verifications", get(routes::verification::queue))
        .route("/admin/verifications/{id}/decide", post(routes::verification::decide_case))
        .route("/admin/profiles/{id}/suspend", post(routes::verification::suspend_profile))
        .route("/admin/audit/verify", get(routes::verification::verify_audit))
        .route("/briefs", post(routes::division_a::create_brief).get(routes::division_a::list_briefs))
        .route("/briefs/{id}", get(routes::division_a::get_brief))
        .route("/creators", get(routes::division_a::search_creators))
        .route("/briefs/{id}/matches", get(routes::division_a::brief_matches))
        .route("/briefs/{id}/invitations", post(routes::division_a::invite))
        .route("/invitations/mine", get(routes::division_a::my_invitations))
        .route("/invitations/{id}/respond", post(routes::division_a::respond))
        .route("/deals/mine", get(routes::deal_room::my_deals))
        .route("/deals/{id}", get(routes::deal_room::get_deal))
        .route("/deals/{id}/messages", get(routes::deal_room::list_messages).post(routes::deal_room::post_message))
        .route("/deals/{id}/offers", post(routes::deal_room::make_offer))
        .route("/offers/{id}/counter", post(routes::deal_room::counter_offer))
        .route("/offers/{id}/reject", post(routes::deal_room::reject_offer))
        .route("/offers/{id}/accept", post(routes::deal_room::accept_offer))
        .route("/ws", get(routes::deal_room::ws))
        .route("/milestones/{id}/fund", post(routes::payments::fund))
        .route("/milestones/{id}/evidence", post(routes::payments::submit_evidence))
        .route("/milestones/{id}/approve", post(routes::payments::approve))
        .route("/milestones/{id}/money", get(routes::payments::milestone_money))
        .route("/admin/ledger", get(routes::payments::admin_ledger))
        .route("/webhooks/payments", post(routes::payments::webhook))
        .route("/disputes/rules", get(routes::disputes::rules))
        .route("/milestones/{id}/dispute", post(routes::disputes::open_dispute))
        .route("/admin/disputes", get(routes::disputes::admin_list))
        .route("/admin/disputes/{id}/decide", post(routes::disputes::admin_decide))
        .route("/admin/jobs/review-expiry", post(routes::disputes::trigger_review_expiry))
        .route("/deals/{id}/ratings", post(routes::reputation::rate))
        .route("/profiles/{id}/reputation", get(routes::reputation::reputation))
        .route("/campaigns/budget-preview", get(routes::division_b::budget_preview))
        .route("/campaigns", post(routes::division_b::create_campaign).get(routes::division_b::list_campaigns))
        .route("/campaigns/{id}", get(routes::division_b::get_campaign))
        .route("/campaigns/{id}/publish", post(routes::division_b::publish))
        .route("/campaigns/{id}/applications", post(routes::division_b::apply).get(routes::division_b::applications))
        .route("/applications/{id}/select", post(routes::division_b::select_lead))
        .route("/campaigns/{id}/fund-incentives", post(routes::division_b::fund_incentives))
        .route("/tasks", get(routes::division_b::my_tasks))
        .route("/campaigns/{id}/participations", post(routes::division_b::enrol).get(routes::division_b::participants))
        .route("/participations/{id}/consent", post(routes::division_b::consent))
        .route("/participations/{id}/submit", post(routes::division_b::submit))
        .route("/participations/{id}/verify", post(routes::division_b::verify_participation))
        .route("/participations/{id}/withdraw", post(routes::division_b::withdraw))
        .route("/campaigns/{id}/report", get(routes::division_b::report))
        .route("/campaigns/{id}/close", post(routes::division_b::close))
        .route("/dashboard", get(routes::dashboard::dashboard))
        .route("/media/avatar", post(routes::media::upload_avatar))
        .route("/media/logo", post(routes::media::upload_logo))
        .route("/media/{id}", get(routes::media::get_media))
        .route("/creators/me/socials/{id}/verify-code", post(routes::ownership::social_code))
        .route("/creators/me/socials/{id}/verify-ready", post(routes::ownership::social_ready))
        .route("/organisations/mine/links", get(routes::ownership::list_links).post(routes::ownership::add_link))
        .route("/organisations/mine/links/{id}", axum::routing::delete(routes::ownership::delete_link))
        .route("/organisations/mine/links/{id}/verify-code", post(routes::ownership::link_code))
        .route("/organisations/mine/links/{id}/verify-ready", post(routes::ownership::link_ready))
        .route("/admin/ownership", get(routes::ownership::admin_queue))
        .route("/admin/ownership/{id}/decide", post(routes::ownership::admin_decide))
        .route("/organisations/mine/profile", axum::routing::put(routes::brands::update_profile))
        .route("/brands/{id}", get(routes::brands::public_brand))
        .route("/admin/brands", get(routes::brands::board))
        .route("/admin/brands/{id}", get(routes::brands::admin_brand))
        .route("/admin/brands/{id}/items/{item}", axum::routing::put(routes::brands::set_item))
        .route("/admin/brands/{id}/recheck", post(routes::brands::complete_recheck))
        .route("/deals/{id}/results", get(routes::tracking::get_results))
        .route("/deals/{id}/tracking", post(routes::tracking::setup))
        .route("/deals/{id}/sales", post(routes::tracking::record_sale))
        .route("/r/{slug}", get(routes::tracking::follow))
        .route("/public/creators/{slug}", get(routes::portfolio::public))
        .route("/results/overview", get(routes::results::overview))
        .route("/deals/{id}/drafts", get(routes::drafts::list).post(routes::drafts::submit))
        .route("/drafts/{id}/review", post(routes::drafts::review))
        .route("/disclosure/check", post(routes::drafts::check))
        .route("/deals/{id}/rehire", post(routes::rehire::rehire))
        .route("/trust/{id}", get(routes::trust::get_trust))
        .route("/invoices", get(routes::invoices::list))
        .route("/invoices/{id}", get(routes::invoices::get))
        .route("/reports/money", get(routes::invoices::report))
        .route("/campaigns/{id}/study", get(routes::studies::results))
        .route("/participations/{id}/proof", post(routes::proof::upload).get(routes::proof::view))
        .route("/deals/{id}/live-posts", get(routes::live_posts::list).post(routes::live_posts::add))
        .route("/live-posts/{id}/check", post(routes::live_posts::check))
        .route("/notifications", get(routes::notifications::list))
        .route("/notifications/unread", get(routes::notifications::unread_count))
        .route("/notifications/read-all", post(routes::notifications::mark_all_read))
        .route("/notifications/{id}/read", post(routes::notifications::mark_read))
        .route("/wallet", get(routes::wallet::get))
        .route("/wallet/top-up", post(routes::wallet::top_up))
        .route("/wallet/withdraw", post(routes::wallet::withdraw))
        .route("/wallet/claim-refunds", post(routes::wallet::claim_refunds))
        .route("/growth", get(routes::growth::get))
        .route("/growth/brief-draft", get(routes::growth::brief_draft))
        .route("/rates/suggest", get(routes::portfolio::suggest))
        .route("/creators/me/share", put(routes::portfolio::set_share))
        .route("/creators/me/posts", get(routes::portfolio::my_posts))
        .route("/creators/me/featured", put(routes::portfolio::set_featured))
        .route("/shortlists", get(routes::shortlists::list).post(routes::shortlists::create))
        .route("/shortlists/{id}", get(routes::shortlists::get).delete(routes::shortlists::delete))
        .route("/shortlists/{id}/items", post(routes::shortlists::add))
        .route("/shortlists/{id}/items/{creator}", axum::routing::delete(routes::shortlists::remove))
        .route("/shortlists/{id}/invite", post(routes::shortlists::invite_all))
        .route("/contract-templates", get(routes::shortlists::templates).post(routes::shortlists::create_template))
        .route("/contract-templates/{id}", axum::routing::delete(routes::shortlists::delete_template))
        .route("/deals/{id}/placements", post(routes::tracking::add_placement))
        .route("/benchmarks", get(routes::benchmarks::index))
        .route("/benchmarks/mine", get(routes::benchmarks::mine))
        .route("/team", get(routes::team::get))
        .route("/team/invites", post(routes::team::invite))
        .route("/team/members/{id}", put(routes::team::set_role).delete(routes::team::remove))
        .route("/me/team-invites", get(routes::team::my_invites))
        .route("/team-invites/{id}/answer", post(routes::team::answer))
        // @routes-end
        ;

    let origins: Vec<HeaderValue> = state
        .cfg
        .allowed_origins
        .iter()
        .filter_map(|o| o.parse().ok())
        .collect();
    let cors = CorsLayer::new()
        .allow_origin(origins)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::DELETE])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            "x-role-profile".parse().unwrap(),
        ])
        .expose_headers([header::CONTENT_DISPOSITION]);

    Router::new()
        .nest("/api/v1", api)
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            limits::rate_limit,
        ))
        .layer(axum::middleware::from_fn(limits::request_id))
        .layer(tower_http::limit::RequestBodyLimitLayer::new(1024 * 1024))
        .layer(SetResponseHeaderLayer::overriding(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::HeaderName::from_static("permissions-policy"),
            HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("strict-origin-when-cross-origin"),
        ))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[tokio::main]
async fn main() -> anyhow_free::Result {
    tracing_subscriber::fmt()
        .with_env_filter(std::env::var("RUST_LOG").unwrap_or_else(|_| "info,sqlx=warn".into()))
        .init();
    let cfg = Config::from_env();
    cfg.validate()?;
    let url = std::env::var("DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres@localhost:5432/ubgm".into());
    let db = PgPoolOptions::new()
        .max_connections(cfg.db_max_connections)
        .connect(&url)
        .await?;
    sqlx::migrate!("../../migrations").run(&db).await?;
    let limiter = limits::RateLimiter::new(cfg.rate_per_min, std::time::Duration::from_secs(60));
    let state = AppState {
        db,
        cfg: Arc::new(cfg),
        hub: Default::default(),
        limiter,
    };
    routes::disputes::spawn_jobs(state.clone());
    routes::identity::seed_dev(&state)
        .await
        .map_err(|e| e.to_string())?;
    // BIND wins; otherwise hosts like Render provide PORT and expect 0.0.0.0.
    let addr: SocketAddr = match (std::env::var("BIND"), std::env::var("PORT")) {
        (Ok(b), _) => b.parse()?,
        (Err(_), Ok(p)) => format!("0.0.0.0:{p}").parse()?,
        _ => "127.0.0.1:8080".parse()?,
    };
    tracing::info!(%addr, env = %state.cfg.env, "amplivoca api listening");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, router(state)).await?;
    Ok(())
}

mod anyhow_free {
    pub type Result = std::result::Result<(), Box<dyn std::error::Error>>;
}
