# Progress Log

## Session: 2026-07-15

### Phase 1: Requirements and discovery
- **Status:** complete
- **Started:** 2026-07-15
- Actions taken:
  - Confirmed clean `main` branch at commit `b11d8b1` tracking `origin/main`.
  - Read AGENTS.md, spec.md, plan.md, todos.md, and test.md.
  - Read the planning-with-files and GitHub publish workflows.
  - Confirmed no relevant prior memory entry for this repository.
  - Located the existing 66-file CBM graph and identified the gateway synthesis, queue, and readiness symbols.
  - Mapped `run_job`, `process::synthesize`, and `AppState` with CBM symbol reads.
  - Checked out and indexed the pinned upstream at the exact configured commit.
  - Confirmed `Qwen3TTS` can persist but currently returns complete audio only.
- Files created/modified:
  - `task_plan.md`
  - `findings.md`
  - `progress.md`
  - `.codex/evolution/state/CODEX_STATE.md`

### Phase 2: Architecture and contracts
- **Status:** complete
- Actions taken:
  - Defined a fixed binary Unix-socket protocol with bounded request and frame sizes.
  - Assigned queue ownership to the C++ worker and kept inference concurrency at one.
  - Defined reference-audio transfer as normalized PCM bytes rather than paths.
  - Defined direct PCM body streaming and temp-file conversion for other formats.
  - Documented the upstream incremental-vocoder limitation explicitly.
- Files created/modified:
  - `docs/worker-protocol.md`
  - `task_plan.md`
  - `findings.md`
  - `progress.md`

### Phase 3: C++ worker implementation
- **Status:** complete
- Actions taken:
  - Added a repo-owned CMake wrapper around the pinned upstream libraries.
  - Added endian-safe request/frame protocol helpers with bounded parsing and UTF-8 validation.
  - Added a persistent `Qwen3TTS` worker with one inference thread, bounded waiting queue, health counters, queue timeouts, and PCM chunk frames.
  - Added model-free Unix socket protocol tests.
- Files created/modified:
  - `cpp/CMakeLists.txt`
  - `cpp/worker_protocol.h`
  - `cpp/worker_protocol.cpp`
  - `cpp/worker_main.cpp`
  - `cpp/tests/test_worker_protocol.cpp`

### Phase 4: Gateway and container integration
- **Status:** complete
- Actions taken:
  - Added the Rust binary protocol client with bounded frame parsing and worker error mapping.
  - Preserved Windows-native compilation through an explicit non-Unix transport error path.
  - Moved queue ownership from the Rust semaphore to the C++ worker.
  - Added direct PCM body streaming and incremental temp-file collection for converted formats.
  - Changed readiness to require a successful worker health exchange and expose queue counters.
  - Updated CPU and CUDA builders to compile/test/copy the worker alongside the CLI.
  - Added a worker/gateway supervising entrypoint with bounded startup and signal forwarding.
  - Moved runtime queue/chunk/socket settings into operator-controlled environment variables.
- Files created/modified:
  - `gateway/Cargo.toml`
  - `gateway/src/main.rs`
  - `gateway/src/config.rs`
  - `gateway/src/state.rs`
  - `gateway/src/worker.rs`
  - `gateway/src/process.rs`
  - `gateway/src/routes/speech.rs`
  - `gateway/src/routes/health.rs`
  - `docker/app.cpu.Dockerfile`
  - `docker/app.cuda.Dockerfile`
  - `docker/runtime-entrypoint.sh`
  - `compose.cpu.yml`
  - `compose.cuda.yml`
  - `.env.example`

## Test Results
| Test | Input | Expected | Actual | Status |
|------|-------|----------|--------|--------|
| Baseline Git state | `git status -sb` | Clean main tracking origin | Clean `main...origin/main` | pass |
| Rust Clippy | `cargo clippy --all-targets --all-features -- -D warnings` | No warnings | Passed | pass |
| Rust unit tests | Native Windows / Linux image builders | Protocol, security, and existing tests pass | 9 Windows; 10 Linux | pass |
| First Linux C++ build | WSLC CPU builder | Worker, CLI, and protocol test compile | Compiled; ctest 1/1 passed before final copy-path failure | partial |
| Final CPU image build | `wslc build -f docker/app.cpu.Dockerfile -t qwen3-tts-cpp:v2-cpu .` | Complete image | Passed; `sha256:3c2e4b88aa7091feb759b8e38e98806da74b635aaf0de687762a834f510c8dd8` | pass |
| CPU readiness | `/health/ready` with real model mounts | Worker ready and queue metrics exposed | Ready; capacity 2, depth 0, active false | pass |
| CPU persistent synthesis | Two sequential PCM requests | Both succeed without model reload | Both HTTP 200; model loaded once; 244650-byte PCM responses | pass |
| CPU bounded queue | `scripts/v2-worker-queue-smoke.ps1 -Concurrency 2` | Observe one active and one queued request | Both HTTP 200; peak queue depth 1; active worker observed | pass |
| CPU model reuse | Container logs after four requests | Persistent model load occurs once | Load marker count 1; completed requests 4 | pass |
| Package static validation | `scripts/validate-package.sh` in model-tools image | Required files, YAML, and shell syntax pass | Passed | pass |
| PowerShell smoke syntax | Parse `scripts/v2-worker-queue-smoke.ps1` as a script block | Valid PowerShell | Passed | pass |
| Final reviewed CPU queue | Two concurrent PCM requests | Active + queued, bounded completion | Both 200; peak depth 1; load count 1 | pass |
| Final CUDA image/smoke | Build and real PCM synthesis | CUDA0 transformer/decoder and valid response | 200; 244650 bytes; 7.280 s; load count 1 | pass |

## Error Log
| Timestamp | Error | Attempt | Resolution |
|-----------|-------|---------|------------|
| 2026-07-15 | Parallel context read failed on expected `rg` no-match exit code | 1 | Re-ran with explicit no-match handling. |
| 2026-07-15 | New CBM project name restored a zero-file artifact | 1 | Reused the prior full index `cbm+cbrlm+E-qwen3-tts-cpp-v1`. |
| 2026-07-15 | CBM trace failed for bare function name `synthesize` | 1 | Switched to qualified-symbol mapping; will retry only if graph traversal is still needed. |
| 2026-07-15 | Direct WSL C++ compile unavailable because no distro is installed | 1 | Defer the same `-Werror` compile/test to the WSLC builder stage. |
| 2026-07-15 | `cargo` command was not on PowerShell PATH | 1 | Retry through `C:\Users\steven\.cargo\bin\cargo.exe`. |
| 2026-07-15 | Rust check failed on stream error inference, Windows unused import, and test Debug bound | 1 | Apply targeted worker codec fixes and rerun. |
| 2026-07-15 | CPU image build used the wrong generated CLI path; Release also disabled `assert` | 1 | Correct the path and keep protocol assertions enabled under `NDEBUG`. |
| 2026-07-15 | `Start-Process curl.exe` concurrent smoke attempt produced three 81-byte API errors | 1 | Replace it with a PowerShell job-based queue smoke harness and poll worker health. |
| 2026-07-15 | Context read referenced non-existent `gateway/src/models.rs` | 1 | Read `gateway/src/types.rs`, which owns `SpeechRequest`. |
| 2026-07-15 | `wslc ps` rejected Docker-style Go-template output formatting | 1 | Use WSLC's supported `table`/`json` formats or query the known container directly. |
| 2026-07-15 | Package validation invoked the model-tools image's default model-conversion entrypoint | 1 | Override the image entrypoint with `sh` for validation commands. |
| 2026-07-15 | Final CPU build wrapper exceeded a 1-second host timeout after reporting image export success | 1 | Verify the tagged image separately with `wslc image inspect`. |
| 2026-07-15 | `wslc image inspect` rejected unsupported Docker-style `--format` | 1 | Use bare `wslc image inspect IMAGE`. |
| 2026-07-15 | First CUDA smoke container exited before readiness and `--rm` removed its logs | 1 | Re-run without `--rm`, inspect the retained exit logs, then apply the narrow fix or configuration correction. |
| 2026-07-15 | CUDA debug logs showed socket ownership verification rejected every valid AF_UNIX listener | 1 | Do not compare the socket FD inode with the filesystem socket-node inode; verify `lstat` is a socket and record that path inode for cleanup checks. |
| 2026-07-15 | CUDA request completed but PowerShell `Invoke-WebRequest -OutFile` returned no response object for header indexing | 1 | Verify the written PCM artifact and worker counter, then issue a response-in-memory request for header capture. |
| 2026-07-15 | First security-hardening patch left the `health.rs` error match arm with a parenthesis instead of a block brace | 1 | Correct the match arm delimiter and rerun formatting/type checks. |

### Phase 5: Verification and documentation
- **Status:** complete
- Integrated the requested `luna_max` review and the final code review findings.
- Hardened socket cleanup, queue mutex behavior, PCM length accounting, multipart admission, reference decoding, voice confinement, response idle handling, and external error messages.
- Updated all V2 architecture, protocol, API, security, test, release, and operator documentation.

### Phase 6: Git delivery
- **Status:** complete
- Final checksums and secret/scope review passed; authenticated public GitHub delivery is the final workflow action.

## 5-Question Reboot Check
| Question | Answer |
|----------|--------|
| Where am I? | Phase 6, Git delivery. |
| Where am I going? | Final checksums, commit, push, and remote verification. |
| What's the goal? | Persistent C++ Qwen3-TTS worker with bounded queue and streaming PCM chunks. |
| What have I learned? | The pipeline can persist; safe v1 streaming is chunked transport after full upstream decode. |
| What have I done? | Implemented, security-reviewed, and verified final CPU/CUDA persistent-worker images with real synthesis. |
