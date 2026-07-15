# Specification

## 1. Scope

V2 is a local/private, low-concurrency TTS service for
`Qwen3-TTS-12Hz-0.6B-Base`. A repo-owned C++ worker loads the pinned GGML/GGUF
runtime once, owns a bounded request queue, and communicates with the Rust Axum
gateway over a local Unix socket.

## 2. API

### `GET /health/live`

Gateway process liveness only.

### `GET /health/ready`

Returns 200 only when the worker executable, FFmpeg, FFprobe, transformer GGUF,
and tokenizer GGUF are visible and a live worker health exchange succeeds. The
response exposes `active`, `queue_depth`, `queue_capacity`, and
`completed_requests`.

### `GET /v1/models`

OpenAI-style model list.

### `GET /v1/voices`

Returns `default` plus safe `.wav` stems from `VOICES_DIR`.

### `POST /v1/audio/speech`

JSON fields:

- `model`: `tts-1` or configured model ID.
- `input`: required, trimmed, limited by `MAX_TEXT_CHARS`.
- `voice`: `default` or mounted voice ID.
- `response_format`: wav/mp3/opus/aac/flac/pcm.
- `speed`: 0.25–4.0.
- `temperature`: 0–2.
- `top_k`: 0–1000.
- `max_tokens`: 64–32768.
- `repetition_penalty`: 0.5–2.

For `response_format=pcm` and `speed=1`, the gateway sends chunked, signed
16-bit little-endian, mono 24 kHz PCM. Other formats are buffered to a temporary
raw PCM file and converted by FFmpeg.

### `POST /v1/audio/voice-clones`

Multipart equivalent with required `reference_audio` and `input`.

## 3. Persistent backend

- The entrypoint starts `qwen3-tts-worker` before the gateway and supervises
  both processes.
- The worker constructs one `Qwen3TTS` instance and loads both models once.
- A fixed, versioned binary protocol carries text, bounded generation
  parameters, normalized reference PCM, metadata, PCM chunks, completion, and
  errors.
- API callers never select the socket, executable, model, or filesystem paths.
- Exact framing and limits are defined in `docs/worker-protocol.md`.

## 4. Audio processing

- Uploaded reference files are bounded by bytes and duration.
- FFmpeg normalizes reference audio to mono, 24 kHz, signed 16-bit PCM WAV.
- The gateway parses normalized WAV and sends raw PCM samples, never a path, to
  the worker.
- Speed and non-PCM output formats use a safe FFmpeg argument array.

## 5. Queue and lifecycle

- Default inference concurrency is exactly one inside the C++ worker.
- The waiting queue is bounded by `WORKER_QUEUE_CAPACITY`.
- The gateway admits at most `WORKER_QUEUE_CAPACITY + 1` backend requests,
  including multipart upload/normalization, so preprocessing cannot bypass the
  worker queue's resource bound.
- Requests exceeding `QUEUE_TIMEOUT_SECS` receive an explicit worker error.
- The readiness endpoint makes queue state observable.
- Client disconnect stops downstream PCM delivery. The pinned upstream exposes
  no in-flight cancellation hook, so an already-running synthesis finishes
  internally before the next queued request begins.
- PCM and encoded response bodies use bounded channels. A downstream client
  that stops consuming chunks is disconnected after
  `WORKER_CONNECT_TIMEOUT_SECS`, releasing its admission permit.
- Multipart field and upload chunk reads use the same idle deadline, preventing
  slow uploads from retaining every gateway admission permit.

## 6. Streaming semantics

The worker emits bounded PCM frames and the Rust gateway applies socket/body
backpressure. However, pinned upstream `Qwen3TTS::synthesize` returns one
complete waveform vector after transformer and vocoder work. Therefore V2
streams PCM transport after synthesis completes; it does not claim first-audio
latency during model generation or incremental vocoder decoding.

## 7. Security

- No user-controlled executable, model, socket, or filesystem path.
- No shell interpolation.
- Protocol request/frame sizes and reference sample counts are bounded before
  allocation.
- Named voice IDs are strict and cannot contain path separators.
- Model and voice mounts are read-only.
- The Unix socket is local and permissioned `0600`.
- Random temporary paths are cleaned on drop.
- Public deployment requires TLS and an external reverse proxy/rate limiter.

## 8. Non-goals

- Incremental transformer/vocoder generation before upstream supports it.
- Hard cancellation of an in-flight upstream synthesis.
- Speaker enrollment database.
- Multi-tenant billing.
- Automatic consent verification.
- Full official CustomVoice/VoiceDesign parity.
- Kubernetes orchestration.
