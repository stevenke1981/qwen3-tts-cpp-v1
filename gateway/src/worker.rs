use std::{io, path::PathBuf, time::Duration};

use axum::body::{Body, Bytes};
use tokio::io::{AsyncRead, AsyncReadExt};
use tokio::sync::{OwnedSemaphorePermit, mpsc};

#[cfg(unix)]
use tokio::io::AsyncWriteExt;

use crate::{error::AppError, types::SynthesisParams};

const MAGIC: u32 = 0x5154_5453;
const VERSION: u16 = 1;
const REQUEST_HEADER_SIZE: usize = 48;
const FRAME_HEADER_SIZE: usize = 12;
const REQUEST_SYNTHESIZE: u16 = 1;
const REQUEST_HEALTH: u16 = 2;
const FLAG_REFERENCE: u32 = 1;
const FRAME_READY: u16 = 1;
const FRAME_META: u16 = 2;
const FRAME_PCM: u16 = 3;
const FRAME_DONE: u16 = 4;
const FRAME_ERROR: u16 = 5;
const SAMPLE_FORMAT_S16LE: u16 = 1;

#[derive(Clone)]
pub struct WorkerClient {
    socket_path: PathBuf,
    connect_timeout: Duration,
    max_frame_bytes: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct WorkerHealth {
    pub loaded: bool,
    pub queue_depth: u32,
    pub queue_capacity: u32,
    pub active: bool,
    pub completed_requests: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct WorkerMeta {
    pub sample_rate: u32,
    pub sample_count: u64,
    pub queue_wait_ms: u64,
    pub synthesis_ms: u64,
}

pub struct WorkerStream {
    #[cfg(unix)]
    stream: tokio::net::UnixStream,
    max_frame_bytes: usize,
    pub meta: WorkerMeta,
    expected_bytes: u64,
    received_bytes: u64,
    frame_timeout: Duration,
}

#[derive(Debug)]
struct Frame {
    kind: u16,
    payload: Vec<u8>,
}

#[allow(clippy::too_many_arguments)]
fn encode_header(
    kind: u16,
    flags: u32,
    text_len: u32,
    reference_samples: u32,
    max_tokens: u32,
    top_k: u32,
    threads: u32,
    language_id: u32,
    queue_timeout_ms: u32,
    temperature: f32,
    repetition_penalty: f32,
) -> [u8; REQUEST_HEADER_SIZE] {
    let mut output = [0u8; REQUEST_HEADER_SIZE];
    put_u32(&mut output[0..4], MAGIC);
    put_u16(&mut output[4..6], VERSION);
    put_u16(&mut output[6..8], kind);
    put_u32(&mut output[8..12], flags);
    put_u32(&mut output[12..16], text_len);
    put_u32(&mut output[16..20], reference_samples);
    put_u32(&mut output[20..24], max_tokens);
    put_u32(&mut output[24..28], top_k);
    put_u32(&mut output[28..32], threads);
    put_u32(&mut output[32..36], language_id);
    put_u32(&mut output[36..40], queue_timeout_ms);
    put_u32(&mut output[40..44], temperature.to_bits());
    put_u32(&mut output[44..48], repetition_penalty.to_bits());
    output
}

impl WorkerClient {
    pub fn new(socket_path: PathBuf, connect_timeout: Duration, max_frame_bytes: usize) -> Self {
        Self {
            socket_path,
            connect_timeout,
            max_frame_bytes,
        }
    }

    #[cfg(unix)]
    pub async fn health(&self) -> Result<WorkerHealth, AppError> {
        tokio::time::timeout(self.connect_timeout, async {
            let mut stream = self.connect().await?;
            let header = encode_header(REQUEST_HEALTH, 0, 0, 0, 0, 0, 0, 0, 0, 0.0, 0.0);
            stream.write_all(&header).await?;
            let frame = read_frame(&mut stream, self.max_frame_bytes).await?;
            match frame.kind {
                FRAME_READY => parse_ready(&frame.payload),
                FRAME_ERROR => Err(parse_worker_error(&frame.payload)),
                value => Err(protocol_error(format!(
                    "expected READY frame, received type {value}"
                ))),
            }
        })
        .await
        .map_err(|_| AppError::BackendUnavailable("worker health check timed out".into()))?
    }

    #[cfg(not(unix))]
    pub async fn health(&self) -> Result<WorkerHealth, AppError> {
        Err(AppError::BackendUnavailable(
            "Unix worker transport is unavailable on this platform".into(),
        ))
    }

    #[cfg(unix)]
    pub async fn synthesize(
        &self,
        params: &SynthesisParams,
        language_id: u32,
        threads: u32,
        queue_timeout: Duration,
        reference_pcm: Option<&[u8]>,
    ) -> Result<WorkerStream, AppError> {
        let text = params.input.as_bytes();
        let text_len = u32::try_from(text.len())
            .map_err(|_| AppError::BadRequest("input is too large for worker protocol".into()))?;
        let reference = reference_pcm.unwrap_or_default();
        if reference.len() % 2 != 0 {
            return Err(AppError::Internal(
                "normalized reference PCM has an odd byte length".into(),
            ));
        }
        let reference_samples = u32::try_from(reference.len() / 2).map_err(|_| {
            AppError::BadRequest("reference audio is too large for worker protocol".into())
        })?;
        let queue_timeout_ms = u32::try_from(queue_timeout.as_millis()).map_err(|_| {
            AppError::Config("queue timeout exceeds the worker protocol limit".into())
        })?;
        let flags = if reference.is_empty() {
            0
        } else {
            FLAG_REFERENCE
        };
        let header = encode_header(
            REQUEST_SYNTHESIZE,
            flags,
            text_len,
            reference_samples,
            params.max_tokens,
            params.top_k,
            threads,
            language_id,
            queue_timeout_ms,
            params.temperature,
            params.repetition_penalty,
        );

        let mut stream = self.connect().await?;
        stream.write_all(&header).await?;
        stream.write_all(text).await?;
        if !reference.is_empty() {
            stream.write_all(reference).await?;
        }
        stream.flush().await?;

        let frame = read_frame(&mut stream, self.max_frame_bytes).await?;
        match frame.kind {
            FRAME_META => {
                let meta = parse_meta(&frame.payload)?;
                let expected_bytes = meta
                    .sample_count
                    .checked_mul(2)
                    .ok_or_else(|| protocol_error("worker sample count overflows PCM size"))?;
                Ok(WorkerStream {
                    stream,
                    max_frame_bytes: self.max_frame_bytes,
                    meta,
                    expected_bytes,
                    received_bytes: 0,
                    frame_timeout: self.connect_timeout,
                })
            }
            FRAME_ERROR => Err(parse_worker_error(&frame.payload)),
            value => Err(protocol_error(format!(
                "expected META frame, received type {value}"
            ))),
        }
    }

    #[cfg(not(unix))]
    pub async fn synthesize(
        &self,
        _params: &SynthesisParams,
        _language_id: u32,
        _threads: u32,
        _queue_timeout: Duration,
        _reference_pcm: Option<&[u8]>,
    ) -> Result<WorkerStream, AppError> {
        Err(AppError::BackendUnavailable(
            "Unix worker transport is unavailable on this platform".into(),
        ))
    }

    #[cfg(unix)]
    async fn connect(&self) -> Result<tokio::net::UnixStream, AppError> {
        tokio::time::timeout(
            self.connect_timeout,
            tokio::net::UnixStream::connect(&self.socket_path),
        )
        .await
        .map_err(|_| {
            AppError::BackendUnavailable(format!(
                "worker connect timeout: {}",
                self.socket_path.display()
            ))
        })?
        .map_err(|error| {
            AppError::BackendUnavailable(format!(
                "cannot connect to worker {}: {error}",
                self.socket_path.display()
            ))
        })
    }
}

impl WorkerStream {
    #[cfg(unix)]
    pub async fn next_pcm_chunk(&mut self) -> Result<Option<Bytes>, AppError> {
        let frame = read_frame(&mut self.stream, self.max_frame_bytes).await?;
        match frame.kind {
            FRAME_PCM => {
                if frame.payload.is_empty() || frame.payload.len() % 2 != 0 {
                    return Err(protocol_error("invalid PCM frame length"));
                }
                let chunk_size = frame.payload.len() as u64;
                let received = self
                    .received_bytes
                    .checked_add(chunk_size)
                    .ok_or_else(|| protocol_error("worker PCM size overflows counter"))?;
                if received > self.expected_bytes {
                    return Err(protocol_error(
                        "worker emitted more PCM than declared in META",
                    ));
                }
                self.received_bytes = received;
                Ok(Some(Bytes::from(frame.payload)))
            }
            FRAME_DONE if frame.payload.is_empty() => {
                if self.received_bytes != self.expected_bytes {
                    return Err(protocol_error(format!(
                        "worker PCM length mismatch: expected {}, received {}",
                        self.expected_bytes, self.received_bytes
                    )));
                }
                Ok(None)
            }
            FRAME_ERROR => Err(parse_worker_error(&frame.payload)),
            value => Err(protocol_error(format!(
                "unexpected worker frame type {value}"
            ))),
        }
    }

    #[cfg(not(unix))]
    pub async fn next_pcm_chunk(&mut self) -> Result<Option<Bytes>, AppError> {
        Err(AppError::BackendUnavailable(
            "Unix worker transport is unavailable on this platform".into(),
        ))
    }

    pub fn into_body(mut self, admission_permit: OwnedSemaphorePermit) -> Body {
        let frame_timeout = self.frame_timeout;
        let (sender, mut receiver) = mpsc::channel::<Result<Bytes, io::Error>>(2);
        tokio::spawn(async move {
            let _admission_permit = admission_permit;
            loop {
                match tokio::time::timeout(frame_timeout, self.next_pcm_chunk()).await {
                    Ok(Ok(Some(chunk))) => {
                        if !matches!(
                            tokio::time::timeout(frame_timeout, sender.send(Ok(chunk))).await,
                            Ok(Ok(()))
                        ) {
                            break;
                        }
                    }
                    Ok(Ok(None)) => break,
                    Ok(Err(error)) => {
                        let _ = sender.try_send(Err(io::Error::other(error.to_string())));
                        break;
                    }
                    Err(_) => {
                        let _ = sender.try_send(Err(io::Error::new(
                            io::ErrorKind::TimedOut,
                            "worker PCM stream timed out",
                        )));
                        break;
                    }
                }
            }
        });
        Body::from_stream(async_stream::stream! {
            while let Some(item) = receiver.recv().await {
                yield item;
            }
        })
    }
}

async fn read_frame<R>(reader: &mut R, max_frame_bytes: usize) -> Result<Frame, AppError>
where
    R: AsyncRead + Unpin,
{
    let mut header = [0u8; FRAME_HEADER_SIZE];
    reader.read_exact(&mut header).await.map_err(|error| {
        AppError::BackendFailed(format!("worker frame header read failed: {error}"))
    })?;
    if get_u32(&header[0..4]) != MAGIC || get_u16(&header[4..6]) != VERSION {
        return Err(protocol_error("invalid worker frame header"));
    }
    let kind = get_u16(&header[6..8]);
    if !(FRAME_READY..=FRAME_ERROR).contains(&kind) {
        return Err(protocol_error(format!("unknown worker frame type {kind}")));
    }
    let size = get_u32(&header[8..12]) as usize;
    if size > max_frame_bytes {
        return Err(protocol_error(format!(
            "worker frame payload {size} exceeds configured maximum {max_frame_bytes}"
        )));
    }
    let mut payload = vec![0u8; size];
    reader.read_exact(&mut payload).await.map_err(|error| {
        AppError::BackendFailed(format!("worker frame payload read failed: {error}"))
    })?;
    Ok(Frame { kind, payload })
}

fn parse_ready(payload: &[u8]) -> Result<WorkerHealth, AppError> {
    if payload.len() != 24 {
        return Err(protocol_error("READY payload must be 24 bytes"));
    }
    Ok(WorkerHealth {
        loaded: get_u32(&payload[0..4]) == 1,
        queue_depth: get_u32(&payload[4..8]),
        queue_capacity: get_u32(&payload[8..12]),
        active: get_u32(&payload[12..16]) == 1,
        completed_requests: get_u64(&payload[16..24]),
    })
}

fn parse_meta(payload: &[u8]) -> Result<WorkerMeta, AppError> {
    if payload.len() != 32 {
        return Err(protocol_error("META payload must be 32 bytes"));
    }
    let channels = get_u16(&payload[4..6]);
    let sample_format = get_u16(&payload[6..8]);
    if channels != 1 || sample_format != SAMPLE_FORMAT_S16LE {
        return Err(protocol_error(format!(
            "unsupported worker PCM format channels={channels} format={sample_format}"
        )));
    }
    let sample_rate = get_u32(&payload[0..4]);
    if sample_rate == 0 || sample_rate > 384_000 {
        return Err(protocol_error("worker sample rate is outside bounds"));
    }
    let sample_count = get_u64(&payload[8..16]);
    if sample_count == 0 {
        return Err(protocol_error("worker sample count must be non-zero"));
    }
    Ok(WorkerMeta {
        sample_rate,
        sample_count,
        queue_wait_ms: get_u64(&payload[16..24]),
        synthesis_ms: get_u64(&payload[24..32]),
    })
}

fn parse_worker_error(payload: &[u8]) -> AppError {
    if payload.len() < 4 {
        return protocol_error("ERROR payload is shorter than four bytes");
    }
    let code = get_u32(&payload[0..4]);
    let message = String::from_utf8_lossy(&payload[4..]).trim().to_owned();
    let message = if message.is_empty() {
        format!("worker error code {code}")
    } else {
        message
    };
    match code {
        1 => AppError::BadRequest(message),
        2 | 3 => AppError::QueueTimeout,
        4 | 6 => AppError::BackendUnavailable(message),
        5 => AppError::BackendFailed(message),
        _ => protocol_error(format!("worker protocol error {code}: {message}")),
    }
}

fn protocol_error(message: impl Into<String>) -> AppError {
    AppError::BackendFailed(format!("worker protocol: {}", message.into()))
}

fn put_u16(output: &mut [u8], value: u16) {
    output.copy_from_slice(&value.to_be_bytes());
}

fn put_u32(output: &mut [u8], value: u32) {
    output.copy_from_slice(&value.to_be_bytes());
}

fn get_u16(input: &[u8]) -> u16 {
    u16::from_be_bytes(input.try_into().expect("two-byte protocol field"))
}

fn get_u32(input: &[u8]) -> u32 {
    u32::from_be_bytes(input.try_into().expect("four-byte protocol field"))
}

fn get_u64(input: &[u8]) -> u64 {
    u64::from_be_bytes(input.try_into().expect("eight-byte protocol field"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(unix))]
    use tokio::io::AsyncWriteExt as _;

    #[test]
    fn request_header_matches_protocol_layout() {
        let header = encode_header(
            REQUEST_SYNTHESIZE,
            FLAG_REFERENCE,
            7,
            9,
            512,
            25,
            6,
            2055,
            12345,
            0.25,
            1.1,
        );
        assert_eq!(get_u32(&header[0..4]), MAGIC);
        assert_eq!(get_u16(&header[4..6]), VERSION);
        assert_eq!(get_u16(&header[6..8]), REQUEST_SYNTHESIZE);
        assert_eq!(get_u32(&header[8..12]), FLAG_REFERENCE);
        assert_eq!(get_u32(&header[12..16]), 7);
        assert_eq!(get_u32(&header[16..20]), 9);
        assert_eq!(f32::from_bits(get_u32(&header[40..44])), 0.25);
    }

    #[tokio::test]
    async fn rejects_oversized_frames_before_allocating_payload() {
        let (mut writer, mut reader) = tokio::io::duplex(64);
        let task = tokio::spawn(async move {
            let mut header = [0u8; FRAME_HEADER_SIZE];
            put_u32(&mut header[0..4], MAGIC);
            put_u16(&mut header[4..6], VERSION);
            put_u16(&mut header[6..8], FRAME_PCM);
            put_u32(&mut header[8..12], 4096);
            writer.write_all(&header).await.unwrap();
        });
        let error = read_frame(&mut reader, 1024).await.unwrap_err();
        assert!(error.to_string().contains("exceeds configured maximum"));
        task.await.unwrap();
    }

    #[test]
    fn maps_queue_errors_without_exposing_protocol_details() {
        let mut payload = Vec::from(2u32.to_be_bytes());
        payload.extend_from_slice(b"queue full");
        assert!(matches!(
            parse_worker_error(&payload),
            AppError::QueueTimeout
        ));
    }

    #[test]
    fn rejects_empty_audio_metadata() {
        let mut payload = vec![0u8; 32];
        put_u32(&mut payload[0..4], 24_000);
        put_u16(&mut payload[4..6], 1);
        put_u16(&mut payload[6..8], SAMPLE_FORMAT_S16LE);
        assert!(
            parse_meta(&payload)
                .unwrap_err()
                .to_string()
                .contains("sample count must be non-zero")
        );
    }
}
