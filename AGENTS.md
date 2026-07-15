# AGENTS.md

## Mission
Build and maintain a secure, reproducible Qwen3-TTS service using a GGML/GGUF C++ runtime and a Rust Axum API gateway.

## Non-negotiable rules
1. Never pass untrusted input through a shell. Use process argument arrays only.
2. Never allow API callers to choose filesystem paths, executable paths, or model paths.
3. Keep model and voice mounts read-only in runtime containers.
4. Default to one synthesis job at a time. Increase concurrency only after memory tests.
5. Do not claim generation-time or first-audio streaming while the selected C++ upstream returns only a complete waveform; distinguish bounded PCM transport chunks from incremental synthesis.
6. Keep the official Qwen model license and the selected C++ runtime license separate.
7. Pin upstream commits and base-image digests before production release.
8. Do not commit model weights, reference voices, API keys, or generated audio.

## Controlled workflow
- Read `spec.md`, `plan.md`, `todos.md`, and `test.md` before modifying code.
- Make the smallest coherent change.
- Run formatting, unit tests, static validation, image builds, and smoke tests when tools are available.
- Record unexecuted validation honestly in `final.md`.
- Destructive commands and force pushes require explicit approval.

## Definition of done
- API validation and authentication work.
- CPU image builds and synthesizes a WAV.
- CUDA image builds and the runtime selects CUDA.
- Named voices cannot escape `VOICES_DIR`.
- Temporary files are cleaned after success, error, and timeout.
- Documentation reflects actual upstream limitations.
