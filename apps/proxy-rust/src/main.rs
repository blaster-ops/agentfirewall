mod auth;
mod config;
mod error;
mod models;
mod policy_engine;
mod rate_limit;
mod routes;

use axum::{
    http::{header, HeaderName, Method},
    middleware,
    routing::{get, post, put},
    Router,
};
use reqwest::Client;
use sqlx::{postgres::PgPoolOptions, PgPool};
use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::config::Config;
use crate::rate_limit::RateLimiter;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub config: Config,
    pub rate_limiter: RateLimiter,
    pub http_client: Client,
}

async fn connect_with_retry(database_url: &str) -> Result<PgPool, sqlx::Error> {
    let mut last_err = None;
    for attempt in 1..=15 {
        match PgPoolOptions::new()
            .max_connections(15)
            .acquire_timeout(Duration::from_secs(5))
            .connect(database_url)
            .await
        {
            Ok(pool) => return Ok(pool),
            Err(err) => {
                tracing::warn!(attempt, "PostgreSQL not ready yet, retrying in 1s");
                last_err = Some(err);
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
    }
    Err(last_err.expect("at least one connection attempt executed"))
}

async fn maybe_run_seed(pool: &PgPool, config: &Config) {
    if !config.seed_demo_data {
        return;
    }

    let seed_path = Path::new(&config.seed_sql_path);
    if !seed_path.exists() {
        tracing::warn!(path = %config.seed_sql_path, "SEED_DEMO_DATA=true but seed file was not found");
        return;
    }

    match std::fs::read_to_string(seed_path) {
        Ok(sql) => match sqlx::raw_sql(&sql).execute(pool).await {
            Ok(_) => tracing::info!(path = %config.seed_sql_path, "Idempotent demo seed applied"),
            Err(err) => tracing::error!(error = %err, "Failed to apply demo seed"),
        },
        Err(err) => tracing::error!(error = %err, path = %config.seed_sql_path, "Could not read seed file"),
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "agentfirewall_proxy=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Config::from_env().unwrap_or_else(|err| {
        tracing::error!(error = %err, "Invalid proxy configuration");
        std::process::exit(1);
    });

    tracing::info!(?config, "Starting AgentFirewall proxy");

    let pool = connect_with_retry(&config.database_url)
        .await
        .unwrap_or_else(|err| {
            tracing::error!(error = %err, "Could not connect to PostgreSQL");
            std::process::exit(1);
        });

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .unwrap_or_else(|err| {
            tracing::error!(error = %err, "Database migration failed");
            std::process::exit(1);
        });
    tracing::info!("Database migrations applied");

    maybe_run_seed(&pool, &config).await;

    let http_client = Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .expect("Failed to construct HTTP client");

    let state = AppState {
        pool,
        config: config.clone(),
        rate_limiter: RateLimiter::new(),
        http_client,
    };

    let proxy_routes = Router::new()
        .route("/v1/proxy/tool-call", post(routes::proxy::handle_tool_call))
        .route(
            "/v1/proxy/approvals/{id}",
            get(routes::proxy::get_own_approval_status),
        )
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::require_api_key,
        ));

    let admin_routes = Router::new()
        .route("/v1/admin/tenants", get(routes::admin::list_tenants))
        .route("/v1/admin/agents", get(routes::admin::list_agents))
        .route(
            "/v1/admin/policies",
            get(routes::admin::list_policies).post(routes::admin::create_policy),
        )
        .route(
            "/v1/admin/policies/{id}",
            put(routes::admin::update_policy).delete(routes::admin::delete_policy),
        )
        .route("/v1/admin/audit-logs", get(routes::admin::list_audit_logs))
        .route("/v1/admin/approvals", get(routes::admin::list_approvals))
        .route(
            "/v1/admin/approvals/{id}/approve",
            post(routes::admin::approve_request),
        )
        .route(
            "/v1/admin/approvals/{id}/reject",
            post(routes::admin::reject_request),
        );

    let cors = CorsLayer::new()
        .allow_origin(tower_http::cors::Any)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::CONTENT_TYPE,
            HeaderName::from_static("x-api-key"),
            HeaderName::from_static("x-admin-token"),
            HeaderName::from_static("x-tenant-id"),
        ]);

    // TraceLayer logs method/path/status/latency only — never request headers or secrets.
    let app = Router::new()
        .route("/health", get(routes::health::health_check))
        .merge(proxy_routes)
        .merge(admin_routes)
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let addr = SocketAddr::from(([0, 0, 0, 0], config.port));
    tracing::info!(%addr, "AgentFirewall proxy listening");

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .expect("Failed to bind TCP listener");
    axum::serve(listener, app)
        .await
        .expect("Axum server exited with error");
}
