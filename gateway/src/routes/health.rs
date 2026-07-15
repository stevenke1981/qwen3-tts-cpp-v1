use axum::{Json, extract::State, http::StatusCode, response::IntoResponse};
use serde::Serialize;

use crate::{process, state::AppState};

#[derive(Serialize)]
struct Health {
    status: &'static str,
    service: &'static str,
    version: &'static str,
    model: String,
}

pub async fn live(State(state): State<AppState>) -> impl IntoResponse {
    Json(Health {
        status: "ok",
        service: "qwen3-tts-gateway",
        version: env!("CARGO_PKG_VERSION"),
        model: state.config.model_id.clone(),
    })
}

pub async fn ready(State(state): State<AppState>) -> impl IntoResponse {
    let missing = process::readiness_failures(&state.config);
    if missing.is_empty() {
        (
            StatusCode::OK,
            Json(serde_json::json!({
                "status": "ready",
                "model": state.config.model_id.as_str(),
                "backend": "qwen3-tts.cpp-cli",
                "streaming": false
            })),
        )
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "status": "not_ready",
                "missing": missing
            })),
        )
    }
}
