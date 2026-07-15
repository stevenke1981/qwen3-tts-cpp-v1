use std::{path::PathBuf, str::FromStr};

use serde::{Deserialize, Serialize};

use crate::{config::Config, error::AppError};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AudioFormat {
    #[default]
    Wav,
    Mp3,
    Opus,
    Aac,
    Flac,
    Pcm,
}

impl AudioFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav => "wav",
            Self::Mp3 => "mp3",
            Self::Opus => "opus",
            Self::Aac => "aac",
            Self::Flac => "flac",
            Self::Pcm => "pcm",
        }
    }

    pub fn content_type(self) -> &'static str {
        match self {
            Self::Wav => "audio/wav",
            Self::Mp3 => "audio/mpeg",
            Self::Opus => "audio/ogg",
            Self::Aac => "audio/aac",
            Self::Flac => "audio/flac",
            Self::Pcm => "application/octet-stream",
        }
    }
}

impl FromStr for AudioFormat {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "wav" => Ok(Self::Wav),
            "mp3" => Ok(Self::Mp3),
            "opus" => Ok(Self::Opus),
            "aac" => Ok(Self::Aac),
            "flac" => Ok(Self::Flac),
            "pcm" => Ok(Self::Pcm),
            _ => Err(AppError::BadRequest(format!(
                "unsupported response_format '{value}'"
            ))),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct SpeechRequest {
    pub model: Option<String>,
    pub input: String,
    pub voice: Option<String>,
    #[serde(default)]
    pub response_format: AudioFormat,
    pub speed: Option<f32>,
    pub temperature: Option<f32>,
    pub top_k: Option<u32>,
    pub max_tokens: Option<u32>,
    pub repetition_penalty: Option<f32>,
}

#[derive(Debug, Clone)]
pub struct SynthesisParams {
    pub input: String,
    pub response_format: AudioFormat,
    pub speed: f32,
    pub temperature: f32,
    pub top_k: u32,
    pub max_tokens: u32,
    pub repetition_penalty: f32,
}

impl SynthesisParams {
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the bounded public API generation parameters"
    )]
    pub fn validate(
        config: &Config,
        input: String,
        response_format: AudioFormat,
        speed: Option<f32>,
        temperature: Option<f32>,
        top_k: Option<u32>,
        max_tokens: Option<u32>,
        repetition_penalty: Option<f32>,
    ) -> Result<Self, AppError> {
        let input = input.trim().to_owned();
        let count = input.chars().count();
        if count == 0 {
            return Err(AppError::BadRequest("input must not be empty".into()));
        }
        if count > config.max_text_chars {
            return Err(AppError::BadRequest(format!(
                "input exceeds MAX_TEXT_CHARS ({})",
                config.max_text_chars
            )));
        }
        if input.contains('\0') {
            return Err(AppError::BadRequest("input contains a NUL byte".into()));
        }

        let speed = speed.unwrap_or(1.0);
        validate_float("speed", speed, 0.25, 4.0)?;
        let temperature = temperature.unwrap_or(config.default_temperature);
        validate_float("temperature", temperature, 0.0, 2.0)?;
        let repetition_penalty = repetition_penalty.unwrap_or(config.default_repetition_penalty);
        validate_float("repetition_penalty", repetition_penalty, 0.5, 2.0)?;
        let top_k = top_k.unwrap_or(config.default_top_k);
        if top_k > 1000 {
            return Err(AppError::BadRequest("top_k must be at most 1000".into()));
        }
        let max_tokens = max_tokens.unwrap_or(config.default_max_tokens);
        if !(64..=32768).contains(&max_tokens) {
            return Err(AppError::BadRequest(
                "max_tokens must be between 64 and 32768".into(),
            ));
        }

        Ok(Self {
            input,
            response_format,
            speed,
            temperature,
            top_k,
            max_tokens,
            repetition_penalty,
        })
    }
}

fn validate_float(name: &str, value: f32, min: f32, max: f32) -> Result<(), AppError> {
    if value.is_finite() && (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(AppError::BadRequest(format!(
            "{name} must be between {min} and {max}"
        )))
    }
}

#[derive(Debug)]
pub struct TempUpload {
    pub path: PathBuf,
    pub size: u64,
}

impl Drop for TempUpload {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_file(&self.path) {
            if error.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(path = %self.path.display(), %error, "failed to remove upload temp file");
            }
        }
    }
}

#[derive(Debug, Serialize)]
pub struct VoiceInfo {
    pub id: String,
    pub object: &'static str,
    pub source: &'static str,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_formats() {
        assert_eq!("wav".parse::<AudioFormat>().unwrap(), AudioFormat::Wav);
        assert_eq!("mp3".parse::<AudioFormat>().unwrap(), AudioFormat::Mp3);
        assert!("xml".parse::<AudioFormat>().is_err());
    }
}
