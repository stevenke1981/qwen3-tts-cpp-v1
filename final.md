# Final Delivery

## Delivered

V2 replaces per-request CLI execution with a repo-owned persistent C++ worker:

- One `Qwen3TTS` model instance per container.
- Versioned, bounded Unix-socket protocol.
- One inference thread and bounded C++ request queue.
- PCM META/chunk/DONE/error frames and chunked HTTP PCM responses.
- Rust gateway admission covering multipart upload, normalization, worker wait,
  and response delivery.
- Bounded response channels with an idle watchdog for stalled clients.
- CPU/OpenBLAS and NVIDIA CUDA images with supervised worker/gateway lifecycle.
- Canonical named-voice confinement, bounded reference decode, generic external
  backend errors, and socket ownership-safe cleanup.

## Verification — 2026-07-15

- Windows Rust format, Clippy with warnings denied, and 9 tests passed.
- Linux release Rust tests passed 10/10 in the image builders, including the
  symlink-escape regression test.
- C++ worker/CLI compiled in CPU and CUDA builders; protocol ctest passed 1/1.
- Package required files, YAML, shell syntax, PowerShell syntax, and diff
  whitespace checks passed.
- Final CPU queue smoke: two concurrent requests, both HTTP 200 and 244,650-byte
  PCM; peak queue depth 1; active worker observed; model loaded once.
- Final CUDA smoke: HTTP 200 and 244,650-byte PCM in 7.280 s; transformer and
  decoder both selected CUDA0; model loaded once.

Final images:

- `qwen3-tts-cpp:v2-cpu` —
  `sha256:3c2e4b88aa7091feb759b8e38e98806da74b635aaf0de687762a834f510c8dd8`
- `qwen3-tts-cpp:v2-cuda` —
  `sha256:ee329ef93ff0c3f1aa0d7a397a220b08fbac3b097ff6b68afd343ff0dfa9c7eb`

## Honest streaming boundary

The worker and gateway transport the completed waveform as bounded PCM chunks.
Pinned upstream still returns audio only after transformer generation and
vocoder decode finish, so this is not generation-time streaming and does not
reduce first-audio latency. In-flight upstream synthesis also cannot yet be
hard-cancelled; a disconnected client stops delivery, while the current model
call finishes internally.

## Remaining release gates

- The pinned community C++ upstream has no explicit license at the verified
  commit; do not redistribute compiled images until licensing is confirmed.
- Full voice-clone error/timeout matrix, all format/speed combinations, k6,
  Python parity, and perceptual quality review remain follow-up validation.
- The C++ accept loop reads one newly accepted local client synchronously with a
  10-second receive timeout. The socket is local mode `0600`, but a future
  protocol revision should remove this head-of-line window.

## Git delivery

The V2 change is delivered on `agent/v2-persistent-worker` to the configured
public GitHub repository. The final task response records the exact commit and
remote URL.
