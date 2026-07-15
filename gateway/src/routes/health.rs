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
    if !missing.is_empty() {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "status": "not_ready",
                "missing": missing
            })),
        );
    }

    match state.worker.health().await {
        Ok(worker) if worker.loaded => (
            StatusCode::OK,
            Json(serde_json::json!({
                "status": "ready",
                "model": state.config.model_id.as_str(),
                "backend": "qwen3-tts.cpp-worker",
                "streaming": "pcm_chunks",
                "queue_depth": worker.queue_depth,
                "queue_capacity": worker.queue_capacity,
                "active": worker.active,
                "completed_requests": worker.completed_requests
            })),
        ),
        Ok(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "status": "not_ready",
                "missing": ["worker models are not loaded"]
            })),
        ),
        Err(error) => {
            tracing::warn!(%error, "worker readiness check failed");
            (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({
                    "status": "not_ready",
                    "missing": ["worker health check failed"]
                })),
            )
        }
    }
}
