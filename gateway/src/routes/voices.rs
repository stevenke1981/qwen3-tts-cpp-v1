use axum::{Json, extract::State};
use serde::Serialize;

use crate::{state::AppState, types::VoiceInfo};

#[derive(Serialize)]
pub struct VoiceList {
    object: &'static str,
    data: Vec<VoiceInfo>,
}

pub async fn list(State(state): State<AppState>) -> Json<VoiceList> {
    let mut data = vec![VoiceInfo {
        id: "default".to_owned(),
        object: "voice",
        source: "model_default",
    }];

    if let Ok(mut entries) = tokio::fs::read_dir(&state.config.voices_dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            let is_wav = path
                .extension()
                .and_then(|value| value.to_str())
                .is_some_and(|value| value.eq_ignore_ascii_case("wav"));
            if !is_wav {
                continue;
            }
            if let Some(id) = path.file_stem().and_then(|value| value.to_str()) {
                if valid_voice_id(id) {
                    data.push(VoiceInfo {
                        id: id.to_owned(),
                        object: "voice",
                        source: "reference_audio",
                    });
                }
            }
        }
    }
    data[1..].sort_by(|a, b| a.id.cmp(&b.id));
    Json(VoiceList {
        object: "list",
        data,
    })
}

pub fn valid_voice_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_voice_ids() {
        assert!(valid_voice_id("taiwan_female-01"));
        assert!(!valid_voice_id("../secret"));
        assert!(!valid_voice_id("voice name"));
    }
}
