# Specification

## 1. Scope
V1 is a local/private TTS service for low-concurrency generation using `Qwen3-TTS-12Hz-0.6B-Base` converted to GGUF and executed by a C++ CLI.

## 2. API

### `GET /health/live`
Process liveness only.

### `GET /health/ready`
Returns 200 only when CLI, FFmpeg, FFprobe, transformer GGUF, and tokenizer GGUF are visible.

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

### `POST /v1/audio/voice-clones`
Multipart equivalent with required `reference_audio` and `input`.

## 3. Backend invocation
The gateway launches `qwen3-tts-cli` without a shell:

```text
qwen3-tts-cli
  -m MODEL_DIR
  -t TEXT
  --language LANGUAGE
  -o OUTPUT.wav
  [-r NORMALIZED_REFERENCE.wav]
  --temperature N
  --top-k N
  --max-tokens N
  --repetition-penalty N
  --threads N
```

`LANGUAGE` is an operator-controlled value from `DEFAULT_LANGUAGE` and is
restricted to the language IDs supported by the pinned C++ CLI. API callers
cannot override it.

## 4. Audio processing
- Uploaded reference files are bounded by bytes and duration.
- FFmpeg normalizes reference audio to mono, 24 kHz, signed 16-bit PCM WAV.
- Generated WAV may be converted to requested output format.
- Speed is applied with a safe FFmpeg `atempo` chain.

## 5. Concurrency
- Default: one concurrent synthesis.
- Additional requests wait on a semaphore up to `QUEUE_TIMEOUT_SECS`.
- Backend execution is killed on timeout/drop.
- CLI mode reloads models per request; concurrency above one can multiply RAM/VRAM usage.

## 6. Security
- No user-controlled executable or model path.
- No shell interpolation.
- Named voice IDs are strict and cannot contain path separators.
- Model and voice mounts are read-only.
- Random temporary paths are used and cleaned on drop.
- Public deployment requires TLS and an external reverse proxy/rate limiter.

## 7. Non-goals
- True streaming generation.
- Speaker enrollment database.
- Multi-tenant billing.
- Automatic consent verification.
- Full official CustomVoice/VoiceDesign parity.
- Kubernetes orchestration.
