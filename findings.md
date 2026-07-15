# Findings & Decisions

## Requirements
- Add a persistent model worker/server directly in the C++ layer.
- Keep the Qwen3-TTS pipeline loaded between requests.
- Provide a bounded request queue with one active synthesis by default.
- Stream PCM chunks rather than waiting for a complete per-request CLI WAV.
- Preserve authentication, path confinement, timeout, cleanup, CPU, and CUDA behavior.
- Verify, commit, and push the completed V2 work.

## Research Findings
- V1 invokes `qwen3-tts-cli` once per request and reloads both GGUF models each time.
- The current spec explicitly lists true streaming as a non-goal because the pinned upstream is CLI-only.
- Existing V2 planning already calls for a forked/pinned C++ runtime, persistent pipeline, local worker protocol, PCM/WAV chunks, cancellation, metrics, warmup, and GPU telemetry.
- Existing measured V1 generation is serialized and uses substantial RAM/VRAM, so V2 must keep inference concurrency at one unless later benchmarks justify more.
- No relevant prior memory entry exists for this repository; the repository documents are the source of truth.
- The existing CBM graph contains 66 files, 226 symbols, and 72 call edges for the project.
- The request path is centered on `routes::speech::run_job`, `process::synthesize`, and `AppState`; readiness currently checks CLI/model/tool files rather than a live worker.
- `process::synthesize` owns the per-request CLI execution and post-generation conversion, while the speech route owns semaphore admission and response construction.
- Existing named-voice and multipart validation is isolated from backend execution and can be preserved while replacing the synthesis transport.
- `run_job` currently acquires a Rust semaphore, wraps the full synthesis call in a timeout, and buffers the complete audio body before responding.
- `process::synthesize` creates a per-request temp directory, optionally normalizes a reference WAV, spawns `qwen3-tts-cli`, waits for a complete output WAV, optionally runs FFmpeg, and reads the whole result into memory.
- `AppState` only owns configuration plus the Rust semaphore; V2 needs a long-lived worker client/health handle instead of a second independent queue.
- Response headers currently identify `qwen3-tts.cpp-cli`; V2 must update this only after the actual worker transport is active.
- Both CPU and CUDA Dockerfiles clone `https://github.com/predict-woo/qwen3-tts.cpp.git` at the pinned commit and currently build only the `qwen3-tts-cli` target.
- Compose, setup scripts, and `.env.example` all expose the same operator-controlled upstream repo/ref inputs; V2 should preserve that reproducibility contract while adding the worker target.
- The pinned upstream was checked out exactly at `b9763a1af4e6f9de2ffabda0613e398727ab318e` and contains public C++ pipeline headers/implementation, a C API, CLI, tokenizer/transformer/decoder components, and CMake targets.
- A dedicated CBM graph for the pinned upstream indexed 51 files, 344 symbols, and 707 edges, enabling symbol-level ownership tracing before implementation.
- Upstream coding rules require C++17, no exceptions/RTTI, `fprintf` logging, bool-plus-error-message error handling, and all public pipeline types in `qwen3_tts`.
- `Qwen3TTS` already exposes `load_models()` and `is_loaded()`; generation orchestrates tokenizer → transformer `generate()` → audio tokenizer decoder, so the pipeline object is the natural persistent owner.
- The CLI entrypoint is a single `main()` around that pipeline; a separate worker executable can reuse the same static libraries without changing model internals first.
- Upstream already has a persistent opaque C API handle (`qwen3_tts_create` / `qwen3_tts_destroy`) and returns float32 mono 24 kHz audio, confirming model reuse is supported by the pipeline object.
- The current upstream synthesis API returns a complete `std::vector<float>` only after transformer generation and vocoder decode; it has progress callbacks for token counts but no audio callback or cancellation hook.
- The current decoder API consumes all generated speech-code frames and produces the final waveform in one call. Therefore the smallest safe V2 can provide chunked PCM transport immediately after synthesis, but true first-audio-before-generation-completes would require a separate incremental-vocoder design with overlap/state handling.
- CMake builds reusable static component libraries and a shared C API library, so a repo-owned `qwen3-tts-worker` target can link `qwen3_tts` without forking model internals.
- The Rust gateway already enables Tokio `net` and `io-util`, so Unix socket IPC fits the existing runtime; only a small stream adapter dependency is needed for Axum chunked bodies.
- V1 currently has two concerns combined in `process::synthesize`: backend execution and FFmpeg output conversion. V2 should split worker PCM transport from optional format/speed conversion.
- The Rust semaphore would duplicate the required C++ queue and prevent worker-owned admission metrics. It should be removed from `AppState`; the worker queue becomes the single synthesis admission point.
- PCM can be returned as a streaming HTTP body with bounded chunks. WAV/MP3/Opus/AAC/FLAC and speed changes still require incremental collection to a temp file followed by FFmpeg, preserving compatibility without buffering the whole result in RAM.
- The worker must send normalized reference samples rather than a reference path; existing upload/name validation stays unchanged and FFmpeg normalization can output raw signed 16-bit 24 kHz mono PCM.

## Technical Decisions
| Decision | Rationale |
|----------|-----------|
| Do not expose model or filesystem paths in the worker request protocol | Preserves the repository security contract. |
| Separate request admission from the single inference executor | Enables queue limits, overload responses, and model reuse without concurrent pipeline access. |
| Treat PCM framing and response metadata as a versioned protocol | Avoids coupling Rust parsing to ad hoc stdout text. |
| Implement a local binary protocol over a Unix socket | Avoids JSON dependencies and shell/path injection while allowing bounded framing and chunked PCM. |
| Send normalized reference audio bytes, never a path | Keeps filesystem choices operator-controlled even inside the local worker boundary. |

## Issues Encountered
| Issue | Resolution |
|-------|------------|
| Initial memory search returned no hits and exit code 1 | Treated no matches as an expected result; no memory-derived facts will be used. |
| A newly requested CBM project name restored an empty artifact | Switched to the existing indexed project `cbm+cbrlm+E-qwen3-tts-cpp-v1`. |
| CBM `trace_path` could not resolve the bare name `synthesize` | Use fully qualified symbol reads and retry trace with the graph-qualified name if needed. |

## Resources
- Repository: `E:\qwen3-tts-cpp-v1`
- Pinned upstream commit: `b9763a1af4e6f9de2ffabda0613e398727ab318e`
- Current gateway: `gateway/src`
- Runtime images: `docker/app.cpu.Dockerfile`, `docker/app.cuda.Dockerfile`
- Pinned upstream inspection checkout: `%TEMP%\qwen3-tts-cpp-upstream-b9763a1`

## Visual/Browser Findings
- None.
