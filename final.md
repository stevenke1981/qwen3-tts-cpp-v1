# Final Delivery

## Delivered
A complete V1 development package for wrapping Qwen3-TTS in a whisper.cpp-like local deployment architecture:
- GGML/GGUF C++ inference adapter.
- Rust Axum gateway.
- CPU and CUDA Docker builds.
- Model conversion tool image.
- OpenAI-style speech API and custom voice-clone API.
- Security limits, output conversion, tests, OpenAPI, and agent documentation.

## Validation status — 2026-07-14

The package was verified on Windows 10 with Rust 1.96, WSLC 2.9.3.0, and an RTX 3070 Ti:

- Rust formatting, Clippy with warnings denied, 5 unit tests, and release build passed.
- Model-tools, CPU, and CUDA images were built from a pinned C++ commit and digest-pinned base images.
- The public 0.6B Base model was downloaded and converted to both required GGUF files.
- CPU and CUDA each generated a valid 5.096875-second Chinese PCM16 mono 24 kHz WAV.
- CUDA selected `CUDA0` for both transformer and decoder.
- Gateway readiness, authentication, speech, voice traversal rejection, and success-path temporary cleanup passed.

Final image IDs:

- `qwen3-tts-model-tools:v1`: `sha256:558403c1d8c32a419fced02aa6f794e0ede3234844e2ee20464fb717b356880e`.
- `qwen3-tts-cpp:v1-cpu`: `sha256:83d05c50e33cf1c812e5bd7f6cdf4fe2bfa0c44e438df95e8450ed4417103205`.
- `qwen3-tts-cpp:v1-cuda`: `sha256:99977fd03edc2f2dfbd33b56f654aa350eff54d815ce6c0cb814f1866ee0ae63`.

Docker Compose hardening, voice-clone/error/timeout cleanup matrices, all format/speed combinations, k6, official Python parity, and perceptual review remain unexecuted and are detailed in `test.md`.

## Architectural decision
V1 wraps the current CLI because it is the smallest viable C++ path. It does not pretend that a CLI-per-request service is equivalent to whisper-server. The highest-priority V2 task is a persistent C++ worker that loads the model once.

## Release gate
Do not publish a production image until:
1. The pinned upstream C++ commit receives a full source review.
2. The upstream publishes or confirms a license for the intended redistribution.
3. Docker Compose hardening and the remaining test matrix pass.
4. Voice cloning is protected by consent and abuse controls.

## Git delivery status

This directory was supplied without a `.git` directory. `git rev-parse`, remote lookup, and branch lookup therefore fail with `fatal: not a git repository`; no existing remote or branch can be inferred safely. No commit or push was performed.
