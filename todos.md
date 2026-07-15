# Todos

## Completed in this package
- [x] Rust Axum service skeleton.
- [x] API-key middleware.
- [x] OpenAI-style speech endpoint.
- [x] Voice-clone multipart endpoint.
- [x] Named voice directory.
- [x] Input, upload, duration, concurrency, queue, and timeout limits.
- [x] Safe direct process invocation.
- [x] FFmpeg normalization and output conversion.
- [x] CPU/OpenBLAS Dockerfile.
- [x] NVIDIA CUDA Dockerfile.
- [x] Model tools Dockerfile and scripts.
- [x] Compose files and hardening.
- [x] OpenAPI, tests, CI, and documentation.

## Must verify on a development machine
- [x] Pin `QWEN3_TTS_CPP_REF` to `b9763a1af4e6f9de2ffabda0613e398727ab318e` and build it.
- [ ] Confirm upstream license before image redistribution. The pinned upstream commit has no explicit `LICENSE`; local verification only.
- [x] Run `cargo fmt --check`, `cargo clippy`, and `cargo test`.
- [x] Build model-tools image and convert both required GGUF models.
- [x] Build CPU image and generate a valid Chinese WAV.
- [x] Build CUDA image, select CUDA for transformer and decoder, and generate a valid Chinese WAV.
- [ ] Compare C++ output with official Python reference.
- [ ] Complete RAM, VRAM, cold-start, and perceptual quality benchmarking. Preliminary CLI measurements are recorded in `test.md`.

## V2
- [x] Add persistent C++ worker/server.
- [x] Keep model loaded between requests.
- [x] Add a bounded request queue with one inference thread.
- [x] Add chunked PCM transport and queue health metrics.
- [x] Supervise the worker and gateway in CPU/CUDA runtime images.
- [ ] Add in-flight cancellation when upstream exposes a safe cancellation hook.
- [ ] Add generation-time PCM streaming when upstream exposes incremental vocoder output.
- [ ] Add robust text chunking for long-form speech.
- [ ] Add optional watermark/disclosure metadata.
- [ ] Evaluate CustomVoice and VoiceDesign C++ support.
