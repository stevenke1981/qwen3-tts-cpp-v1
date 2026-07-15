# Changelog

## 0.2.0 - 2026-07-15
- Added a persistent C++ worker that loads Qwen3-TTS models once per container.
- Added a versioned, bounded Unix-socket protocol with a single inference thread and request queue.
- Added chunked PCM transport through the Rust gateway with queue/synthesis metadata headers.
- Added live worker queue metrics to readiness and supervised worker/gateway lifecycle handling.
- Added CPU/CUDA V2 image builds and a concurrent queue smoke test.
- Documented that pinned upstream still returns a complete waveform, so chunks begin after synthesis rather than during incremental vocoder decoding.

## 0.1.0 - 2026-07-14
- Initial development package.
- Rust Axum API gateway.
- OpenAI-style `/v1/audio/speech` endpoint.
- Multipart `/v1/audio/voice-clones` endpoint.
- Named reference voices from a read-only directory.
- WAV, MP3, Opus, AAC, FLAC, and PCM output through FFmpeg.
- CPU and NVIDIA CUDA Docker builds.
- Separate model conversion image; Python is not present in runtime images.
- Health, model, voice, authentication, limits, CI, OpenAPI, and smoke-test assets.
