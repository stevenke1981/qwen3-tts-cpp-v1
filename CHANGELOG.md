# Changelog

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
