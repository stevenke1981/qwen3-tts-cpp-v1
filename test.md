# Test Plan

## Static validation

```bash
./scripts/validate-package.sh
```

## Rust

```bash
cd gateway
cargo fmt --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test
cargo build --release
```

## C++ worker protocol

The CPU/CUDA builder runs the model-free protocol test with warnings denied:

```bash
cmake -S cpp -B build -DQWEN3_TTS_SOURCE_DIR=/src/qwen3-tts.cpp
cmake --build build --target qwen3-tts-worker qwen3-tts-cli test_worker_protocol
ctest --test-dir build --output-on-failure
```

## Model preparation

```bash
./scripts/setup-models.sh
ls -lh models/*.gguf
```

Expected files:
- `qwen3-tts-0.6b-f16.gguf`
- `qwen3-tts-tokenizer-f16.gguf`

## CPU image

```bash
docker compose -f compose.cpu.yml build --no-cache
docker compose -f compose.cpu.yml up -d
docker compose -f compose.cpu.yml ps
docker compose -f compose.cpu.yml logs --tail=200
./scripts/smoke-test.sh
```

Acceptance:
- Ready endpoint returns 200.
- Ready endpoint exposes live worker queue state.
- Speech endpoint creates a non-empty playable WAV.
- Two concurrent PCM requests observe one active and one queued job.
- Multiple requests produce exactly one persistent model-load log marker.
- Container runs as UID 10001.
- Root filesystem is read-only.
- Invalid API key returns 401.
- Unknown voice and path traversal return 400.

## Voice clone

```bash
./scripts/voice-clone-test.sh ./authorized-reference.wav
```

Acceptance:
- MP3/M4A/WAV reference files are normalized.
- Too-large, too-short, too-long, corrupt, or executable uploads fail.
- Temporary files disappear after completion.

## CUDA

```bash
nvidia-smi
docker run --rm --gpus all nvidia/cuda:12.8.1-runtime-ubuntu24.04 nvidia-smi
docker compose -f compose.cuda.yml up -d --build
docker compose -f compose.cuda.yml logs -f
```

Acceptance:
- GGML logs select CUDA rather than CPU.
- Output is valid and perceptually comparable to CPU.
- Model remains loaded and is reused by subsequent requests.

## Format matrix
Test wav, mp3, opus, aac, flac, pcm and speeds 0.25, 0.5, 1.0, 2.0, 4.0.

## Load test

```bash
k6 run -e API_KEY=change-me tests/k6-smoke.js
```

V2 keeps one model instance resident and one inference job active. The objective
is bounded queue correctness, model reuse, backpressure, and stability rather
than unbounded throughput.

For a focused two-request check:

```powershell
$env:BASE_URL = "http://127.0.0.1:8000"
$env:API_KEY = "change-me"
.\scripts\v2-worker-queue-smoke.ps1 -Concurrency 2
```

## Executed V2 verification — 2026-07-15

### Static and unit validation

- Windows-native `cargo clippy --all-targets --all-features -- -D warnings`: passed.
- Windows-native `cargo test --all-features`: passed, 9 tests.
- Linux release `cargo test --locked` inside both image builders: passed, 10
  tests, including named-voice symlink escape confinement.
- Linux C++ worker/CLI build in the WSLC CPU builder: passed.
- C++ model-free protocol `ctest`: passed, 1/1.
- Runtime entrypoint `sh -n`: passed.

### CPU persistent worker

- Final `qwen3-tts-cpp:v2-cpu` image ID:
  `sha256:3c2e4b88aa7091feb759b8e38e98806da74b635aaf0de687762a834f510c8dd8`.
- Readiness returned worker backend, queue capacity/depth, active state, and
  completed request count.
- Two sequential deterministic PCM requests returned HTTP 200 and 244,650 bytes
  each. Request times were 20.484 s and 18.188 s.
- Final two-request queue smoke returned HTTP 200 for both 244,650-byte PCM
  bodies in 20.886 s and 40.266 s, observed `active=true`, and reached
  `peak_queue_depth=1`.
- Four completed requests produced exactly one persistent model-load log marker.
- PCM responses reported `x-tts-backend: qwen3-tts.cpp-worker`,
  `x-tts-streaming: pcm`, 24 kHz sample rate, and chunked transfer encoding.

### Streaming boundary

The worker emits bounded PCM frames and the gateway streams those frames into
the HTTP body. The pinned upstream still returns a complete waveform only after
synthesis, so this verification does not claim generation-time first-audio
streaming.

### CUDA persistent worker

- Final `qwen3-tts-cpp:v2-cuda` image ID:
  `sha256:ee329ef93ff0c3f1aa0d7a397a220b08fbac3b097ff6b68afd343ff0dfa9c7eb`.
- Real deterministic PCM request returned HTTP 200, 244,650 bytes, in 7.280 s;
  worker synthesis metadata reported 7.254 s, 24 kHz, and 122,325 samples.
- Logs selected `CUDA0` for both `TTSTransformer` and
  `AudioTokenizerDecoder`.
- The persistent model load marker appeared exactly once.

## Executed V1 baseline verification — 2026-07-14

Environment: Windows 10, WSLC 2.9.3.0, RTX 3070 Ti 8 GB, driver 596.36.

### Rust and package

- `cargo fmt --check`: passed.
- `cargo clippy --all-targets --all-features -- -D warnings`: passed.
- `cargo test`: passed, 5 tests.
- `cargo build --release`: passed.
- Package YAML/required-file and shell syntax validation: passed in the model-tools container.

### Reproducible build inputs

- C++ upstream pinned to `b9763a1af4e6f9de2ffabda0613e398727ab318e`.
- Rust dependencies locked in `gateway/Cargo.lock` and built with `--locked`.
- CPU, CUDA, Rust, and model-tools base images are pinned by digest.
- Upstream has no explicit license file at the pinned commit; redistribution remains blocked.

### Images and model conversion

- `qwen3-tts-model-tools:v1`: built and converted the public 0.6B Base model.
- `qwen3-tts-cpp:v1-cpu`: built successfully.
- `qwen3-tts-cpp:v1-cuda`: built successfully after disabling non-runtime GGML tests and linking the CUDA driver stub during the build stage.
- Generated GGUF sizes: 1,835,428,960 bytes (TTS) and 341,157,120 bytes (tokenizer). These files remain ignored under `models/`.

### Real synthesis

Both commands used 64 tokens, deterministic sampling, Chinese language selection, read-only model mounts, and container-local temporary output.

- CPU: `TTSTransformer backend: BLAS`; 5.096875 s WAV, PCM16 mono 24 kHz, 244,694 bytes; load 3.206 s, synthesis 20.197 s, RTF 3.963, reported RSS 2.33 GB.
- CUDA: `TTSTransformer backend: CUDA0` and `AudioTokenizerDecoder backend: CUDA0`; 5.096875 s WAV, PCM16 mono 24 kHz, 244,694 bytes; load 2.964 s, synthesis 6.938 s, RTF 1.361, reported RSS peak 1007.43 MB.
- CPU and CUDA deterministic output SHA-256: `dde30f0ebfcb2fbdbde9c5573abe29262ac289c3dc3310cae3855843dd12ffde`.

### Gateway smoke

- Ready endpoint with models: 200.
- Authenticated speech request: 200, `audio/wav`, non-empty RIFF (244,694 bytes).
- Wrong API key: 401.
- Traversal voice ID (`../escape`): 400.
- Temporary directory entries after successful synthesis: 0.
- Image user: UID/GID 10001.

### Not executed

- Docker Compose runtime hardening (`read_only`, `cap_drop`, `no-new-privileges`) because Docker CLI/Compose is not installed; images were built and run with WSLC.
- Voice-clone upload matrix, all output formats/speeds, timeout/error cleanup, k6 load, Python parity, complete VRAM telemetry, and perceptual quality review.
