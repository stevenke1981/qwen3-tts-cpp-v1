#![cfg_attr(
    not(unix),
    allow(
        dead_code,
        reason = "the production worker transport is Unix-only; Windows builds retain protocol tests and explicit runtime errors"
    )
)]

mod config;
mod error;
mod middleware;
mod process;
mod routes;
mod state;
mod types;
mod worker;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    middleware as axum_middleware,
    routing::{get, post},
};
use config::Config;
use error::AppError;
use middleware::auth::require_api_key;
use state::AppState;
use tower_http::{catch_panic::CatchPanicLayer, limit::RequestBodyLimitLayer, trace::TraceLayer};
use tracing::info;
use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<(), AppError> {
    init_tracing();

    let config = Config::from_env()?;
    tokio::fs::create_dir_all(&config.temp_dir).await?;
    let cors = config.cors_layer()?;
    let bind_addr = config.bind_addr;
    let max_body = config.max_reference_bytes.saturating_add(2 * 1024 * 1024);
    let state = AppState::new(config);

    let protected = Router::new()
        .route("/v1/models", get(routes::models::list))
        .route("/v1/voices", get(routes::voices::list))
        .route("/v1/audio/speech", post(routes::speech::speech))
        .route("/v1/audio/voice-clones", post(routes::speech::voice_clone))
        .route_layer(axum_middleware::from_fn_with_state(
            state.clone(),
            require_api_key,
        ));

    let app = Router::new()
        .route("/health/live", get(routes::health::live))
        .route("/health/ready", get(routes::health::ready))
        .merge(protected)
        .layer(DefaultBodyLimit::max(max_body))
        .layer(RequestBodyLimitLayer::new(max_body))
        .layer(cors)
        .layer(CatchPanicLayer::new())
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(bind_addr)
        .await
        .map_err(|error| AppError::Config(format!("cannot bind {bind_addr}: {error}")))?;

    info!(%bind_addr, "Qwen3-TTS gateway listening");
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .map_err(|error| AppError::Internal(error.to_string()))
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,qwen3_tts_gateway=debug,tower_http=info"));

    tracing_subscriber::registry()
        .with(filter)
        .with(tracing_subscriber::fmt::layer().json())
        .init();
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}
