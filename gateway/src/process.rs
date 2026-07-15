use std::{
    env,
    path::{Path, PathBuf},
    process::Stdio,
};

use tempfile::Builder;
use tokio::{fs, process::Command, time::timeout};

use crate::{
    config::Config,
    error::AppError,
    types::{AudioFormat, SynthesisParams},
};

pub struct GeneratedAudio {
    pub bytes: Vec<u8>,
    pub format: AudioFormat,
}

pub fn readiness_failures(config: &Config) -> Vec<String> {
    let mut missing = Vec::new();
    if !executable_exists(&config.cli_path) {
        missing.push(format!("CLI: {}", config.cli_path.display()));
    }
    if !config.tts_model_path().is_file() {
        missing.push(format!("model: {}", config.tts_model_path().display()));
    }
    if !config.tokenizer_model_path().is_file() {
        missing.push(format!(
            "tokenizer: {}",
            config.tokenizer_model_path().display()
        ));
    }
    if !executable_exists(&config.ffmpeg_path) {
        missing.push(format!("ffmpeg: {}", config.ffmpeg_path.display()));
    }
    if !executable_exists(&config.ffprobe_path) {
        missing.push(format!("ffprobe: {}", config.ffprobe_path.display()));
    }
    missing
}

pub async fn synthesize(
    config: &Config,
    params: &SynthesisParams,
    reference_audio: Option<&Path>,
) -> Result<GeneratedAudio, AppError> {
    let missing = readiness_failures(config);
    if !missing.is_empty() {
        return Err(AppError::BackendUnavailable(missing.join(", ")));
    }

    let work = Builder::new()
        .prefix("qwen3-tts-")
        .tempdir_in(&config.temp_dir)
        .map_err(|error| AppError::Io(error.to_string()))?;
    let output_wav = work.path().join("generated.wav");

    let normalized_reference = if let Some(reference) = reference_audio {
        let output = work.path().join("reference.wav");
        normalize_reference(config, reference, &output).await?;
        Some(output)
    } else {
        None
    };

    let mut command = Command::new(&config.cli_path);
    command
        .arg("-m")
        .arg(&config.model_dir)
        .arg("-t")
        .arg(&params.input)
        .arg("--language")
        .arg(&config.language)
        .arg("-o")
        .arg(&output_wav)
        .arg("--temperature")
        .arg(params.temperature.to_string())
        .arg("--top-k")
        .arg(params.top_k.to_string())
        .arg("--max-tokens")
        .arg(params.max_tokens.to_string())
        .arg("--repetition-penalty")
        .arg(params.repetition_penalty.to_string())
        .arg("--threads")
        .arg(config.threads.to_string())
        .env("QWEN3_TTS_LOW_MEM", if config.low_mem { "1" } else { "0" })
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    if let Some(reference) = normalized_reference.as_deref() {
        command.arg("-r").arg(reference);
    }

    let child = command
        .spawn()
        .map_err(|error| AppError::BackendUnavailable(error.to_string()))?;
    let output = timeout(config.request_timeout, child.wait_with_output())
        .await
        .map_err(|_| AppError::BackendTimeout)??;

    if !output.status.success() {
        return Err(AppError::BackendFailed(clean_process_message(
            &output.stderr,
            &output.stdout,
        )));
    }
    if !output_wav.is_file() {
        return Err(AppError::BackendFailed(
            "backend exited successfully but did not create a WAV file".into(),
        ));
    }

    let final_path = if params.response_format == AudioFormat::Wav
        && (params.speed - 1.0).abs() < f32::EPSILON
    {
        output_wav
    } else {
        let converted = work
            .path()
            .join(format!("output.{}", params.response_format.extension()));
        convert_output(
            config,
            &output_wav,
            &converted,
            params.response_format,
            params.speed,
        )
        .await?;
        converted
    };

    let bytes = fs::read(&final_path).await?;
    if bytes.is_empty() {
        return Err(AppError::BackendFailed("generated audio is empty".into()));
    }
    Ok(GeneratedAudio {
        bytes,
        format: params.response_format,
    })
}

async fn normalize_reference(config: &Config, input: &Path, output: &Path) -> Result<(), AppError> {
    let decoded = Command::new(&config.ffmpeg_path)
        .arg("-nostdin")
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-y")
        .arg("-i")
        .arg(input)
        .arg("-vn")
        .arg("-ac")
        .arg("1")
        .arg("-ar")
        .arg("24000")
        .arg("-c:a")
        .arg("pcm_s16le")
        .arg(output)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|error| AppError::BadRequest(format!("cannot decode reference audio: {error}")))?;
    if !decoded.status.success() {
        let detail = String::from_utf8_lossy(&decoded.stderr);
        tracing::debug!(error = %detail.trim(), "reference audio decode failed");
        return Err(AppError::BadRequest(
            "reference_audio is not a supported audio file".into(),
        ));
    }

    let probe = Command::new(&config.ffprobe_path)
        .arg("-v")
        .arg("error")
        .arg("-show_entries")
        .arg("format=duration")
        .arg("-of")
        .arg("default=noprint_wrappers=1:nokey=1")
        .arg(output)
        .stdin(Stdio::null())
        .output()
        .await?;
    if !probe.status.success() {
        return Err(AppError::BadRequest(
            "cannot determine reference_audio duration".into(),
        ));
    }
    let duration: f64 = String::from_utf8_lossy(&probe.stdout)
        .trim()
        .parse()
        .map_err(|_| AppError::BadRequest("invalid reference_audio duration".into()))?;
    if !duration.is_finite() || duration < 0.5 {
        return Err(AppError::BadRequest(
            "reference_audio must be at least 0.5 seconds".into(),
        ));
    }
    if duration > config.max_reference_seconds {
        return Err(AppError::BadRequest(format!(
            "reference_audio exceeds MAX_REFERENCE_SECONDS ({})",
            config.max_reference_seconds
        )));
    }
    Ok(())
}

async fn convert_output(
    config: &Config,
    input: &Path,
    output: &Path,
    format: AudioFormat,
    speed: f32,
) -> Result<(), AppError> {
    let mut command = Command::new(&config.ffmpeg_path);
    command
        .arg("-nostdin")
        .arg("-hide_banner")
        .arg("-loglevel")
        .arg("error")
        .arg("-y")
        .arg("-i")
        .arg(input)
        .arg("-vn");

    if (speed - 1.0).abs() >= f32::EPSILON {
        command.arg("-filter:a").arg(atempo_filter(speed));
    }

    match format {
        AudioFormat::Wav => {
            command.arg("-c:a").arg("pcm_s16le");
        }
        AudioFormat::Mp3 => {
            command
                .arg("-c:a")
                .arg("libmp3lame")
                .arg("-b:a")
                .arg("192k");
        }
        AudioFormat::Opus => {
            command.arg("-c:a").arg("libopus").arg("-b:a").arg("96k");
        }
        AudioFormat::Aac => {
            command.arg("-c:a").arg("aac").arg("-b:a").arg("160k");
        }
        AudioFormat::Flac => {
            command.arg("-c:a").arg("flac");
        }
        AudioFormat::Pcm => {
            command
                .arg("-f")
                .arg("s16le")
                .arg("-c:a")
                .arg("pcm_s16le")
                .arg("-ar")
                .arg("24000")
                .arg("-ac")
                .arg("1");
        }
    }

    let result = command
        .arg(output)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .output()
        .await?;
    if !result.status.success() {
        return Err(AppError::BackendFailed(format!(
            "FFmpeg conversion failed: {}",
            String::from_utf8_lossy(&result.stderr).trim()
        )));
    }
    Ok(())
}

fn atempo_filter(speed: f32) -> String {
    let mut remaining = speed;
    let mut filters = Vec::new();
    while remaining < 0.5 {
        filters.push("atempo=0.5".to_owned());
        remaining /= 0.5;
    }
    while remaining > 2.0 {
        filters.push("atempo=2.0".to_owned());
        remaining /= 2.0;
    }
    filters.push(format!("atempo={remaining:.6}"));
    filters.join(",")
}

fn clean_process_message(stderr: &[u8], stdout: &[u8]) -> String {
    let raw = if stderr.is_empty() { stdout } else { stderr };
    let message = String::from_utf8_lossy(raw).trim().to_owned();
    if message.is_empty() {
        "backend returned a non-zero exit status".into()
    } else {
        message.chars().take(4000).collect()
    }
}

fn executable_exists(path: &Path) -> bool {
    if path.components().count() > 1 {
        return path.is_file();
    }
    let Some(paths) = env::var_os("PATH") else {
        return false;
    };
    env::split_paths(&paths).any(|dir| {
        let candidate: PathBuf = dir.join(path);
        candidate.is_file()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_atempo_chains() {
        assert_eq!(atempo_filter(1.0), "atempo=1.000000");
        assert_eq!(atempo_filter(4.0), "atempo=2.0,atempo=2.000000");
        assert_eq!(atempo_filter(0.25), "atempo=0.5,atempo=0.500000");
    }
}
