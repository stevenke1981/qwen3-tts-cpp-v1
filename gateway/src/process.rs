use std::{
    env, io,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use axum::body::{Body, Bytes};
use tempfile::Builder;
use tokio::{
    fs::{self, OpenOptions},
    io::AsyncWriteExt,
    process::Command,
    sync::{OwnedSemaphorePermit, mpsc},
    time::timeout,
};

use crate::{
    config::Config,
    error::AppError,
    types::{AudioFormat, SynthesisParams},
    worker::{WorkerClient, WorkerMeta},
};

pub struct GeneratedAudio {
    pub body: Body,
    pub format: AudioFormat,
    pub streaming: bool,
    pub meta: WorkerMeta,
}

pub fn readiness_failures(config: &Config) -> Vec<String> {
    let mut missing = Vec::new();
    if !executable_exists(&config.worker_path) {
        missing.push("worker executable".into());
    }
    if !config.tts_model_path().is_file() {
        missing.push("TTS model".into());
    }
    if !config.tokenizer_model_path().is_file() {
        missing.push("tokenizer model".into());
    }
    if !executable_exists(&config.ffmpeg_path) {
        missing.push("FFmpeg executable".into());
    }
    if !executable_exists(&config.ffprobe_path) {
        missing.push("FFprobe executable".into());
    }
    missing
}

pub async fn synthesize(
    config: &Config,
    worker: &WorkerClient,
    params: &SynthesisParams,
    reference_audio: Option<&Path>,
    admission_permit: OwnedSemaphorePermit,
) -> Result<GeneratedAudio, AppError> {
    let missing = readiness_failures(config);
    if !missing.is_empty() {
        return Err(AppError::BackendUnavailable(missing.join(", ")));
    }

    let work = Builder::new()
        .prefix("qwen3-tts-")
        .tempdir_in(&config.temp_dir)
        .map_err(|error| AppError::Io(error.to_string()))?;
    let reference_pcm = if let Some(reference) = reference_audio {
        let output = work.path().join("reference.wav");
        normalize_reference(config, reference, &output).await?;
        Some(read_pcm_wav(&output).await?)
    } else {
        None
    };

    let threads = u32::try_from(config.threads)
        .map_err(|_| AppError::Config("THREADS exceeds the worker protocol limit".into()))?;
    let mut generated = worker
        .synthesize(
            params,
            config.language_id(),
            threads,
            config.queue_timeout,
            reference_pcm.as_deref(),
        )
        .await?;
    let meta = generated.meta;

    if params.response_format == AudioFormat::Pcm && (params.speed - 1.0).abs() < f32::EPSILON {
        return Ok(GeneratedAudio {
            body: generated.into_body(admission_permit),
            format: AudioFormat::Pcm,
            streaming: true,
            meta,
        });
    }

    let raw_pcm = work.path().join("generated.pcm");
    let mut output = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&raw_pcm)
        .await?;
    let expected_bytes = meta
        .sample_count
        .checked_mul(2)
        .ok_or_else(|| AppError::BackendFailed("worker sample count overflow".into()))?;
    let mut received_bytes = 0u64;
    while let Some(chunk) = generated.next_pcm_chunk().await? {
        received_bytes = received_bytes
            .checked_add(chunk.len() as u64)
            .ok_or_else(|| AppError::BackendFailed("worker PCM size overflow".into()))?;
        if received_bytes > expected_bytes {
            return Err(AppError::BackendFailed(
                "worker emitted more PCM than declared".into(),
            ));
        }
        output.write_all(&chunk).await?;
    }
    output.flush().await?;
    drop(output);
    if received_bytes != expected_bytes || received_bytes == 0 {
        return Err(AppError::BackendFailed(format!(
            "worker PCM length mismatch: expected {expected_bytes}, received {received_bytes}"
        )));
    }

    let final_path = work
        .path()
        .join(format!("output.{}", params.response_format.extension()));
    convert_output(
        config,
        &raw_pcm,
        &final_path,
        meta.sample_rate,
        params.response_format,
        params.speed,
    )
    .await?;
    let bytes = fs::read(&final_path).await?;
    if bytes.is_empty() {
        return Err(AppError::BackendFailed("generated audio is empty".into()));
    }
    Ok(GeneratedAudio {
        body: buffered_body(bytes, admission_permit, config.worker_connect_timeout),
        format: params.response_format,
        streaming: false,
        meta,
    })
}

fn buffered_body(
    bytes: Vec<u8>,
    admission_permit: OwnedSemaphorePermit,
    idle_timeout: Duration,
) -> Body {
    const CHUNK_BYTES: usize = 64 * 1024;
    let (sender, mut receiver) = mpsc::channel::<Result<Bytes, io::Error>>(2);
    tokio::spawn(async move {
        let _admission_permit = admission_permit;
        for chunk in bytes.chunks(CHUNK_BYTES) {
            let item = Ok(Bytes::copy_from_slice(chunk));
            if !matches!(timeout(idle_timeout, sender.send(item)).await, Ok(Ok(()))) {
                break;
            }
        }
    });
    Body::from_stream(async_stream::stream! {
        while let Some(item) = receiver.recv().await {
            yield item;
        }
    })
}

async fn read_pcm_wav(path: &Path) -> Result<Vec<u8>, AppError> {
    let wav = fs::read(path).await?;
    if wav.len() < 12 || &wav[0..4] != b"RIFF" || &wav[8..12] != b"WAVE" {
        return Err(AppError::BadRequest(
            "normalized reference audio is not a RIFF/WAVE file".into(),
        ));
    }
    let mut offset = 12usize;
    let mut valid_format = false;
    let mut data = None;
    while offset.checked_add(8).is_some_and(|end| end <= wav.len()) {
        let id = &wav[offset..offset + 4];
        let size = u32::from_le_bytes(
            wav[offset + 4..offset + 8]
                .try_into()
                .expect("four-byte WAV chunk size"),
        ) as usize;
        let start = offset + 8;
        let end = start
            .checked_add(size)
            .ok_or_else(|| AppError::BadRequest("invalid WAV chunk size".into()))?;
        if end > wav.len() {
            return Err(AppError::BadRequest("truncated normalized WAV".into()));
        }
        if id == b"fmt " && size >= 16 {
            let audio_format = u16::from_le_bytes(wav[start..start + 2].try_into().unwrap());
            let channels = u16::from_le_bytes(wav[start + 2..start + 4].try_into().unwrap());
            let sample_rate = u32::from_le_bytes(wav[start + 4..start + 8].try_into().unwrap());
            let bits = u16::from_le_bytes(wav[start + 14..start + 16].try_into().unwrap());
            valid_format =
                audio_format == 1 && channels == 1 && sample_rate == 24_000 && bits == 16;
        } else if id == b"data" {
            data = Some(wav[start..end].to_vec());
        }
        offset = end + (size & 1);
    }
    if !valid_format {
        return Err(AppError::BadRequest(
            "normalized reference WAV is not PCM16 mono 24 kHz".into(),
        ));
    }
    let data =
        data.ok_or_else(|| AppError::BadRequest("normalized WAV has no data chunk".into()))?;
    if data.is_empty() || data.len() % 2 != 0 {
        return Err(AppError::BadRequest(
            "normalized reference PCM is empty or misaligned".into(),
        ));
    }
    Ok(data)
}

async fn normalize_reference(config: &Config, input: &Path, output: &Path) -> Result<(), AppError> {
    const TOOL_TIMEOUT: Duration = Duration::from_secs(30);
    let decode_limit = config.max_reference_seconds + 0.1;
    let mut decode_command = Command::new(&config.ffmpeg_path);
    decode_command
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
        .arg("-t")
        .arg(decode_limit.to_string())
        .arg(output)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let decoded = timeout(TOOL_TIMEOUT, decode_command.output())
        .await
        .map_err(|_| AppError::BadRequest("reference_audio decode timed out".into()))?
        .map_err(|error| AppError::BadRequest(format!("cannot decode reference audio: {error}")))?;
    if !decoded.status.success() {
        let detail = String::from_utf8_lossy(&decoded.stderr);
        tracing::debug!(error = %detail.trim(), "reference audio decode failed");
        return Err(AppError::BadRequest(
            "reference_audio is not a supported audio file".into(),
        ));
    }

    let maximum_output_bytes = ((decode_limit * 24_000.0 * 2.0).ceil() as u64).saturating_add(4096);
    if fs::metadata(output).await?.len() > maximum_output_bytes {
        return Err(AppError::PayloadTooLarge);
    }

    let mut probe_command = Command::new(&config.ffprobe_path);
    probe_command
        .arg("-v")
        .arg("error")
        .arg("-show_entries")
        .arg("format=duration")
        .arg("-of")
        .arg("default=noprint_wrappers=1:nokey=1")
        .arg(output)
        .stdin(Stdio::null())
        .kill_on_drop(true);
    let probe = timeout(TOOL_TIMEOUT, probe_command.output())
        .await
        .map_err(|_| AppError::BadRequest("reference_audio probe timed out".into()))??;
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
    sample_rate: u32,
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
        .arg("-f")
        .arg("s16le")
        .arg("-ar")
        .arg(sample_rate.to_string())
        .arg("-ac")
        .arg("1")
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
                .arg(sample_rate.to_string())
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
