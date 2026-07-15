use std::path::{Path, PathBuf};

use axum::{
    Json,
    body::Body,
    extract::{Multipart, State},
    http::{Response, header},
};
use tokio::{fs::OpenOptions, io::AsyncWriteExt, time::timeout};
use uuid::Uuid;

use crate::{
    error::AppError,
    process,
    routes::voices::valid_voice_id,
    state::AppState,
    types::{AudioFormat, SpeechRequest, SynthesisParams, TempUpload},
};

const ALLOWED_REFERENCE_EXTENSIONS: &[&str] = &[
    "wav", "mp3", "m4a", "mp4", "mpeg", "mpga", "webm", "ogg", "opus", "flac", "aac", "mov", "mkv",
];

pub async fn speech(
    State(state): State<AppState>,
    Json(request): Json<SpeechRequest>,
) -> Result<Response<Body>, AppError> {
    validate_model(&state, request.model.as_deref())?;
    let params = SynthesisParams::validate(
        &state.config,
        request.input,
        request.response_format,
        request.speed,
        request.temperature,
        request.top_k,
        request.max_tokens,
        request.repetition_penalty,
    )?;
    let voice = request.voice.as_deref().unwrap_or("default");
    let reference = resolve_named_voice(&state, voice)?;
    run_job(state, params, reference.as_deref()).await
}

pub async fn voice_clone(
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<Response<Body>, AppError> {
    let parsed = parse_clone_multipart(&state, multipart).await?;
    let CloneMultipart {
        reference,
        model,
        params,
    } = parsed;
    validate_model(&state, model.as_deref())?;
    run_job(state, params, Some(&reference.path)).await
}

async fn run_job(
    state: AppState,
    params: SynthesisParams,
    reference: Option<&Path>,
) -> Result<Response<Body>, AppError> {
    let permit = timeout(
        state.config.queue_timeout,
        state.jobs.clone().acquire_owned(),
    )
    .await
    .map_err(|_| AppError::QueueTimeout)?
    .map_err(|_| AppError::Internal("job semaphore is closed".into()))?;

    let request_id = Uuid::new_v4().to_string();
    tracing::info!(%request_id, chars = params.input.chars().count(), "starting synthesis");
    let result = timeout(
        state.config.request_timeout,
        process::synthesize(&state.config, &params, reference),
    )
    .await
    .map_err(|_| AppError::BackendTimeout)?;
    drop(permit);
    let generated = result?;

    Response::builder()
        .status(200)
        .header(header::CONTENT_TYPE, generated.format.content_type())
        .header(
            header::CONTENT_DISPOSITION,
            format!(
                "inline; filename=\"speech.{}\"",
                generated.format.extension()
            ),
        )
        .header("x-tts-model", state.config.model_id.as_str())
        .header("x-tts-backend", "qwen3-tts.cpp-cli")
        .header("x-request-id", request_id)
        .body(Body::from(generated.bytes))
        .map_err(|error| AppError::Internal(error.to_string()))
}

fn resolve_named_voice(state: &AppState, voice: &str) -> Result<Option<PathBuf>, AppError> {
    if voice == "default" {
        return Ok(None);
    }
    if !valid_voice_id(voice) {
        return Err(AppError::BadRequest("invalid voice ID".into()));
    }
    let path = state.config.voices_dir.join(format!("{voice}.wav"));
    if !path.is_file() {
        return Err(AppError::BadRequest(format!(
            "unknown voice '{voice}'; query /v1/voices"
        )));
    }
    Ok(Some(path))
}

struct CloneMultipart {
    reference: TempUpload,
    model: Option<String>,
    params: SynthesisParams,
}

async fn parse_clone_multipart(
    state: &AppState,
    mut multipart: Multipart,
) -> Result<CloneMultipart, AppError> {
    tokio::fs::create_dir_all(&state.config.temp_dir).await?;
    let mut reference = None;
    let mut model = None;
    let mut input = None;
    let mut response_format = AudioFormat::Wav;
    let mut speed = None;
    let mut temperature = None;
    let mut top_k = None;
    let mut max_tokens = None;
    let mut repetition_penalty = None;

    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|error| AppError::Multipart(error.to_string()))?
    {
        let name = field.name().unwrap_or_default().to_owned();
        match name.as_str() {
            "reference_audio" | "file" => {
                if reference.is_some() {
                    return Err(AppError::BadRequest(
                        "only one reference_audio field is allowed".into(),
                    ));
                }
                let original_name = field
                    .file_name()
                    .map(safe_file_name)
                    .transpose()?
                    .unwrap_or_else(|| "reference.wav".to_owned());
                validate_extension(&original_name)?;
                let path = state
                    .config
                    .temp_dir
                    .join(format!("{}.reference", Uuid::new_v4()));
                let mut upload = TempUpload { path, size: 0 };
                let mut output = OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(&upload.path)
                    .await?;
                while let Some(chunk) = field
                    .chunk()
                    .await
                    .map_err(|error| AppError::Multipart(error.to_string()))?
                {
                    upload.size = upload.size.saturating_add(chunk.len() as u64);
                    if upload.size > state.config.max_reference_bytes as u64 {
                        drop(output);
                        return Err(AppError::PayloadTooLarge);
                    }
                    output.write_all(&chunk).await?;
                }
                output.flush().await?;
                if upload.size == 0 {
                    return Err(AppError::BadRequest("reference_audio is empty".into()));
                }
                reference = Some(upload);
            }
            "input" | "text" => {
                input = Some(read_text(field, state.config.max_text_chars * 4).await?)
            }
            "model" => model = Some(read_text(field, 128).await?),
            "response_format" => response_format = read_text(field, 16).await?.parse()?,
            "speed" => speed = Some(parse_field(field, "speed").await?),
            "temperature" => temperature = Some(parse_field(field, "temperature").await?),
            "top_k" => top_k = Some(parse_field(field, "top_k").await?),
            "max_tokens" => max_tokens = Some(parse_field(field, "max_tokens").await?),
            "repetition_penalty" => {
                repetition_penalty = Some(parse_field(field, "repetition_penalty").await?)
            }
            _ => tracing::debug!(field = %name, "ignoring unsupported multipart field"),
        }
    }

    let reference =
        reference.ok_or_else(|| AppError::BadRequest("missing reference_audio field".into()))?;
    let input = input.ok_or_else(|| AppError::BadRequest("missing input field".into()))?;
    let params = SynthesisParams::validate(
        &state.config,
        input,
        response_format,
        speed,
        temperature,
        top_k,
        max_tokens,
        repetition_penalty,
    )?;
    Ok(CloneMultipart {
        reference,
        model,
        params,
    })
}

async fn parse_field<T>(
    field: axum::extract::multipart::Field<'_>,
    name: &str,
) -> Result<T, AppError>
where
    T: std::str::FromStr,
{
    read_text(field, 32)
        .await?
        .parse()
        .map_err(|_| AppError::BadRequest(format!("{name} has an invalid value")))
}

async fn read_text(
    field: axum::extract::multipart::Field<'_>,
    max_bytes: usize,
) -> Result<String, AppError> {
    let value = field
        .text()
        .await
        .map_err(|error| AppError::Multipart(error.to_string()))?;
    if value.len() > max_bytes {
        return Err(AppError::BadRequest(format!(
            "multipart text field exceeds {max_bytes} bytes"
        )));
    }
    Ok(value.trim().to_owned())
}

fn safe_file_name(value: &str) -> Result<String, AppError> {
    let normalized = value.replace('\\', "/");
    let file_name = Path::new(&normalized)
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| AppError::BadRequest("invalid file name".into()))?;
    if file_name.is_empty() || file_name.len() > 255 || file_name.contains('\0') {
        return Err(AppError::BadRequest("invalid file name".into()));
    }
    Ok(file_name.to_owned())
}

fn validate_extension(file_name: &str) -> Result<(), AppError> {
    let extension = Path::new(file_name)
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| AppError::BadRequest("reference audio needs an extension".into()))?;
    if ALLOWED_REFERENCE_EXTENSIONS.contains(&extension.as_str()) {
        Ok(())
    } else {
        Err(AppError::BadRequest(format!(
            "unsupported reference audio extension '.{extension}'"
        )))
    }
}

fn validate_model(state: &AppState, model: Option<&str>) -> Result<(), AppError> {
    match model {
        None | Some("") | Some("tts-1") => Ok(()),
        Some(value) if value == state.config.model_id => Ok(()),
        Some(value) => Err(AppError::BadRequest(format!(
            "unknown model '{value}'; use 'tts-1' or '{}'",
            state.config.model_id
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_names() {
        assert_eq!(safe_file_name(r"C:\\temp\\voice.wav").unwrap(), "voice.wav");
        assert!(validate_extension("voice.mp3").is_ok());
        assert!(validate_extension("voice.exe").is_err());
    }
}
