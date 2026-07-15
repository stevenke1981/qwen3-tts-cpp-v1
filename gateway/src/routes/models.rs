use axum::{Json, extract::State, response::IntoResponse};
use serde::Serialize;

use crate::state::AppState;

#[derive(Serialize)]
struct ModelList {
    object: &'static str,
    data: Vec<Model>,
}

#[derive(Serialize)]
struct Model {
    id: String,
    object: &'static str,
    created: u64,
    owned_by: &'static str,
}

pub async fn list(State(state): State<AppState>) -> impl IntoResponse {
    Json(ModelList {
        object: "list",
        data: vec![Model {
            id: state.config.model_id.clone(),
            object: "model",
            created: 1_752_451_200,
            owned_by: "local",
        }],
    })
}
