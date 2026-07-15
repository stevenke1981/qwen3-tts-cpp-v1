use std::{env, net::SocketAddr, path::PathBuf, time::Duration};

use http::{HeaderName, HeaderValue, Method, header};
use tower_http::cors::{Any, CorsLayer};

use crate::error::AppError;

#[derive(Clone, Debug)]
pub struct Config {
    pub bind_addr: SocketAddr,
    pub api_key: Option<String>,
    pub model_id: String,
    pub language: String,
    pub worker_path: PathBuf,
    pub worker_socket: PathBuf,
    pub model_dir: PathBuf,
    pub tts_model_file: String,
    pub tokenizer_model_file: String,
    pub voices_dir: PathBuf,
    pub temp_dir: PathBuf,
    pub ffmpeg_path: PathBuf,
    pub ffprobe_path: PathBuf,
    pub max_text_chars: usize,
    pub max_reference_bytes: usize,
    pub max_reference_seconds: f64,
    pub queue_timeout: Duration,
    pub request_timeout: Duration,
    pub worker_connect_timeout: Duration,
    pub worker_max_frame_bytes: usize,
    pub worker_queue_capacity: usize,
    pub threads: usize,
    pub default_temperature: f32,
    pub default_top_k: u32,
    pub default_max_tokens: u32,
    pub default_repetition_penalty: f32,
    pub cors_allow_origin: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, AppError> {
        let bind_addr = value("BIND_ADDR", "0.0.0.0:8000")
            .parse()
            .map_err(|error| AppError::Config(format!("invalid BIND_ADDR: {error}")))?;
        let model_id = checked_string("MODEL_ID", "qwen3-tts-0.6b-base")?;
        let language = checked_string("DEFAULT_LANGUAGE", "zh")?;
        if !matches!(
            language.as_str(),
            "en" | "ru" | "zh" | "ja" | "ko" | "de" | "fr" | "es"
        ) {
            return Err(AppError::Config(
                "DEFAULT_LANGUAGE must be one of en, ru, zh, ja, ko, de, fr, es".into(),
            ));
        }
        let tts_model_file = checked_file_name("TTS_MODEL_FILE", "qwen3-tts-0.6b-f16.gguf")?;
        let tokenizer_model_file =
            checked_file_name("TOKENIZER_MODEL_FILE", "qwen3-tts-tokenizer-f16.gguf")?;

        let max_reference_mb = parse_env::<usize>("MAX_REFERENCE_MB", 30)?;
        if max_reference_mb == 0 {
            return Err(AppError::Config(
                "MAX_REFERENCE_MB must be greater than zero".into(),
            ));
        }
        let max_reference_bytes = max_reference_mb
            .checked_mul(1024 * 1024)
            .ok_or_else(|| AppError::Config("MAX_REFERENCE_MB is too large".into()))?;
        let max_text_chars = parse_env::<usize>("MAX_TEXT_CHARS", 2000)?;
        if max_text_chars == 0 {
            return Err(AppError::Config(
                "MAX_TEXT_CHARS must be greater than zero".into(),
            ));
        }
        let threads = parse_env::<usize>("THREADS", 4)?;
        if threads == 0 {
            return Err(AppError::Config("THREADS must be greater than zero".into()));
        }

        let max_reference_seconds = parse_env::<f64>("MAX_REFERENCE_SECONDS", 30.0)?;
        if !max_reference_seconds.is_finite() || max_reference_seconds < 0.5 {
            return Err(AppError::Config(
                "MAX_REFERENCE_SECONDS must be finite and at least 0.5".into(),
            ));
        }
        let queue_timeout_secs = parse_env::<u64>("QUEUE_TIMEOUT_SECS", 60)?;
        let request_timeout_secs = parse_env::<u64>("REQUEST_TIMEOUT_SECS", 1800)?;
        let worker_connect_timeout_secs = parse_env::<u64>("WORKER_CONNECT_TIMEOUT_SECS", 5)?;
        if queue_timeout_secs == 0 || request_timeout_secs == 0 || worker_connect_timeout_secs == 0
        {
            return Err(AppError::Config(
                "queue, request, and worker connect timeouts must be greater than zero".into(),
            ));
        }
        let queue_timeout_ms = queue_timeout_secs
            .checked_mul(1000)
            .ok_or_else(|| AppError::Config("QUEUE_TIMEOUT_SECS is too large".into()))?;
        if queue_timeout_ms > u32::MAX as u64 {
            return Err(AppError::Config(
                "QUEUE_TIMEOUT_SECS exceeds the worker protocol limit".into(),
            ));
        }
        let worker_max_frame_bytes = parse_env::<usize>("WORKER_MAX_FRAME_BYTES", 1024 * 1024)?;
        if !(8192..=16 * 1024 * 1024).contains(&worker_max_frame_bytes) {
            return Err(AppError::Config(
                "WORKER_MAX_FRAME_BYTES must be between 8192 and 16777216".into(),
            ));
        }
        let worker_queue_capacity = parse_env::<usize>("WORKER_QUEUE_CAPACITY", 8)?;
        if !(1..=1024).contains(&worker_queue_capacity) {
            return Err(AppError::Config(
                "WORKER_QUEUE_CAPACITY must be between 1 and 1024".into(),
            ));
        }
        let worker_pcm_chunk_samples = parse_env::<usize>("WORKER_PCM_CHUNK_SAMPLES", 4096)?;
        let worker_pcm_frame_bytes = worker_pcm_chunk_samples
            .checked_mul(2)
            .ok_or_else(|| AppError::Config("WORKER_PCM_CHUNK_SAMPLES is too large".into()))?;
        if worker_pcm_chunk_samples == 0 || worker_pcm_frame_bytes > worker_max_frame_bytes {
            return Err(AppError::Config(
                "WORKER_PCM_CHUNK_SAMPLES must fit within WORKER_MAX_FRAME_BYTES".into(),
            ));
        }
        let worker_max_reference_samples =
            parse_env::<u64>("WORKER_MAX_REFERENCE_SAMPLES", 720_000)?;
        let required_reference_samples = (max_reference_seconds * 24_000.0).ceil() as u64;
        if worker_max_reference_samples == 0
            || worker_max_reference_samples < required_reference_samples
            || worker_max_reference_samples > u32::MAX as u64
        {
            return Err(AppError::Config(
                "WORKER_MAX_REFERENCE_SAMPLES must cover MAX_REFERENCE_SECONDS and fit the protocol"
                    .into(),
            ));
        }
        let worker_max_text_bytes = parse_env::<usize>("WORKER_MAX_TEXT_BYTES", 8192)?;
        let required_text_bytes = max_text_chars
            .checked_mul(4)
            .ok_or_else(|| AppError::Config("MAX_TEXT_CHARS is too large".into()))?;
        if worker_max_text_bytes < required_text_bytes || worker_max_text_bytes > u32::MAX as usize
        {
            return Err(AppError::Config(
                "WORKER_MAX_TEXT_BYTES must cover worst-case UTF-8 input and fit the protocol"
                    .into(),
            ));
        }

        let default_temperature = parse_env::<f32>("DEFAULT_TEMPERATURE", 0.9)?;
        validate_range("DEFAULT_TEMPERATURE", default_temperature, 0.0, 2.0)?;
        let default_top_k = parse_env::<u32>("DEFAULT_TOP_K", 50)?;
        if default_top_k > 1000 {
            return Err(AppError::Config(
                "DEFAULT_TOP_K must be at most 1000".into(),
            ));
        }
        let default_max_tokens = parse_env::<u32>("DEFAULT_MAX_TOKENS", 4096)?;
        if !(64..=32768).contains(&default_max_tokens) {
            return Err(AppError::Config(
                "DEFAULT_MAX_TOKENS must be between 64 and 32768".into(),
            ));
        }
        let default_repetition_penalty = parse_env::<f32>("DEFAULT_REPETITION_PENALTY", 1.05)?;
        validate_range(
            "DEFAULT_REPETITION_PENALTY",
            default_repetition_penalty,
            0.5,
            2.0,
        )?;

        Ok(Self {
            bind_addr,
            api_key: env::var("API_KEY")
                .ok()
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty()),
            model_id,
            language,
            worker_path: PathBuf::from(value(
                "QWEN3_TTS_WORKER",
                "/usr/local/bin/qwen3-tts-worker",
            )),
            worker_socket: PathBuf::from(value(
                "QWEN3_TTS_WORKER_SOCKET",
                "/tmp/tts-gateway/qwen3-tts-worker.sock",
            )),
            model_dir: PathBuf::from(value("MODEL_DIR", "/models")),
            tts_model_file,
            tokenizer_model_file,
            voices_dir: PathBuf::from(value("VOICES_DIR", "/voices")),
            temp_dir: PathBuf::from(value("TEMP_DIR", "/tmp/tts-gateway")),
            ffmpeg_path: PathBuf::from(value("FFMPEG_PATH", "ffmpeg")),
            ffprobe_path: PathBuf::from(value("FFPROBE_PATH", "ffprobe")),
            max_text_chars,
            max_reference_bytes,
            max_reference_seconds,
            queue_timeout: Duration::from_secs(queue_timeout_secs),
            request_timeout: Duration::from_secs(request_timeout_secs),
            worker_connect_timeout: Duration::from_secs(worker_connect_timeout_secs),
            worker_max_frame_bytes,
            worker_queue_capacity,
            threads,
            default_temperature,
            default_top_k,
            default_max_tokens,
            default_repetition_penalty,
            cors_allow_origin: env::var("CORS_ALLOW_ORIGIN")
                .ok()
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty()),
        })
    }

    pub fn tts_model_path(&self) -> PathBuf {
        self.model_dir.join(&self.tts_model_file)
    }

    pub fn tokenizer_model_path(&self) -> PathBuf {
        self.model_dir.join(&self.tokenizer_model_file)
    }

    pub fn language_id(&self) -> u32 {
        match self.language.as_str() {
            "en" => 2050,
            "de" => 2053,
            "es" => 2054,
            "zh" => 2055,
            "ja" => 2058,
            "fr" => 2061,
            "ko" => 2064,
            "ru" => 2069,
            _ => unreachable!("language was validated in Config::from_env"),
        }
    }

    pub fn cors_layer(&self) -> Result<CorsLayer, AppError> {
        let layer = CorsLayer::new()
            .allow_methods([Method::GET, Method::POST])
            .allow_headers([
                header::AUTHORIZATION,
                header::CONTENT_TYPE,
                HeaderName::from_static("x-api-key"),
            ]);

        match self.cors_allow_origin.as_deref() {
            None => Ok(layer),
            Some("*") => Ok(layer.allow_origin(Any)),
            Some(origin) => {
                let value = origin.parse::<HeaderValue>().map_err(|error| {
                    AppError::Config(format!("invalid CORS_ALLOW_ORIGIN: {error}"))
                })?;
                Ok(layer.allow_origin(value))
            }
        }
    }
}

fn checked_string(name: &str, default: &str) -> Result<String, AppError> {
    let result = value(name, default);
    if result.is_empty() || result.chars().any(char::is_control) {
        return Err(AppError::Config(format!(
            "{name} contains invalid characters"
        )));
    }
    Ok(result)
}

fn checked_file_name(name: &str, default: &str) -> Result<String, AppError> {
    let result = checked_string(name, default)?;
    if result.contains('/') || result.contains('\\') || result == "." || result == ".." {
        return Err(AppError::Config(format!("{name} must be a file name")));
    }
    Ok(result)
}

fn validate_range(name: &str, value: f32, min: f32, max: f32) -> Result<(), AppError> {
    if value.is_finite() && (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(AppError::Config(format!(
            "{name} must be between {min} and {max}"
        )))
    }
}

fn value(name: &str, default: &str) -> String {
    env::var(name).unwrap_or_else(|_| default.to_owned())
}

fn parse_env<T>(name: &str, default: T) -> Result<T, AppError>
where
    T: std::str::FromStr,
    T::Err: std::fmt::Display,
{
    match env::var(name) {
        Ok(value) => value
            .parse()
            .map_err(|error| AppError::Config(format!("invalid {name}: {error}"))),
        Err(_) => Ok(default),
    }
}
