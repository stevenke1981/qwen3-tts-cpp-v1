# Task Plan: V2 Persistent C++ Worker and PCM Streaming

## Goal
Deliver a production-oriented V2 path where a C++ worker loads Qwen3-TTS once, queues synthesis requests, streams PCM chunks, integrates with the Rust gateway, passes focused tests, and is committed and pushed to GitHub.

## Current Phase
Complete

## Phases

### Phase 1: Requirements and discovery
- [x] Read repository instructions and V1 planning documents.
- [x] Index and trace the current gateway/runtime integration.
- [x] Inspect the pinned upstream C++ runtime and determine the smallest durable fork/patch boundary.
- **Status:** complete

### Phase 2: Architecture and contracts
- [x] Define the worker protocol, queue behavior, lifecycle, cancellation, and PCM chunk framing.
- [x] Define gateway compatibility and fallback behavior.
- [x] Record security, backpressure, and cleanup invariants.
- **Status:** complete

### Phase 3: C++ worker implementation
- [x] Add a persistent C++ server that owns the loaded pipeline.
- [x] Add bounded request queue and one-at-a-time inference.
- [x] Stream PCM chunks with explicit terminal/error frames.
- [x] Add unit/integration seams that do not require model weights.
- **Status:** complete

### Phase 4: Gateway and container integration
- [x] Replace per-request CLI execution with the worker client path.
- [x] Stream responses with bounded buffering and disconnect-aware chunk delivery.
- [x] Update CPU/CUDA images and runtime entrypoints.
- **Status:** complete

### Phase 5: Verification and documentation
- [x] Run formatting, static analysis, unit/integration tests, package validation, image builds, and smoke tests where available.
- [x] Update spec.md, plan.md, todos.md, test.md, final.md, README.md, OpenAPI, manifests, and checksums.
- [x] Record every unexecuted validation honestly.
- **Status:** complete

### Phase 6: Git delivery
- [x] Review scope and secrets/artifacts.
- [x] Commit the V2 change.
- [x] Push to GitHub and verify the remote branch.
- **Status:** complete

## Key Questions
1. Which pinned upstream symbols own model loading and generation, and can they remain alive safely across requests?
2. What framing gives the Rust gateway deterministic metadata, PCM chunks, completion, and errors without shell or path injection?
3. How should disconnect cancellation interact with a non-interruptible upstream generation loop?
4. Can CPU and CUDA images share the same worker source and protocol?

## Decisions Made
| Decision | Rationale |
|----------|-----------|
| Implement streaming in the C++ layer | The user explicitly requires avoiding per-request model reload and V1 forbids claiming streaming while upstream is CLI-only. |
| Keep default inference concurrency at one | Repository safety rule and measured RAM/VRAM behavior require serialization until memory tests justify more. |
| Use a bounded queue and bounded PCM buffering | Prevent unbounded memory growth and make overload behavior observable. |
| Use a versioned binary protocol over a local Unix socket | Keeps framing deterministic, removes shell/path interpolation, and needs no third-party C++ parser. |
| Stream PCM transport after full upstream synthesis | The pinned decoder returns one complete waveform; incremental decoding is not safe to invent without overlap/state support. |
| Keep non-PCM compatibility through temp-file FFmpeg conversion | Enables bounded gateway memory while retaining existing formats and speed controls. |
| Bound gateway admission at worker queue capacity plus one | Keeps multipart preprocessing and response delivery bounded without hiding the C++ worker queue. |
| Use bounded body channels with an idle watchdog | Releases permits when clients stop consuming PCM or encoded responses. |

## Errors Encountered
| Error | Attempt | Resolution |
|-------|---------|------------|
| Parallel context read aborted because an `rg` no-match exit code propagated as failure | 1 | Re-ran reads with explicit no-match handling. |
| CBM trace could not resolve bare `synthesize` | 1 | Continue with qualified symbol mapping and graph-qualified trace input. |
| `wsl.exe` protocol-test compile failed because no WSL distribution is installed | 1 | Run the C++ protocol test in the WSLC image build instead; WSLC itself is available. |
| `cargo` was not on the current PowerShell PATH | 1 | Use the known user-level path `C:\Users\steven\.cargo\bin\cargo.exe`. |
| First Rust check found Windows-only unused import, ambiguous body-stream error type, and missing test `Debug` | 1 | Gate the Unix write trait, use an explicitly typed stream, and derive `Debug` for protocol frames. |
| First CPU image build copied the CLI from the wrong CMake subdirectory; Release also disabled test `assert` checks | 1 | Fix the generated path and force protocol assertions to remain active under `NDEBUG`. |
| Concurrent smoke requests launched through `Start-Process curl.exe` returned 81-byte API errors because argument quoting produced invalid JSON | 1 | Replace the launcher with a PowerShell job-based queue smoke test that passes structured arguments without shell interpolation. |
| A context read referenced the non-existent `gateway/src/models.rs` path | 1 | Read the actual request schema from `gateway/src/types.rs`. |
| `wslc ps` rejected a Docker-style Go-template `--format` value | 1 | Use WSLC's supported `table` or `json` output instead. |
| Model-tools package validation entered its default conversion command | 1 | Re-run with `--entrypoint sh` so the validation script is executed directly. |
| Final CPU build call timed out at the host wrapper after WSLC reported successful image export | 1 | Confirm the tag and ID with a separate image inspection. |
| WSLC image inspection rejected Docker's `--format` option | 1 | Use WSLC's bare image inspection command. |
| First CUDA smoke container exited before readiness and was auto-removed with its logs | 1 | Re-run without auto-removal so the root cause remains inspectable. |
| Runtime smoke exposed invalid AF_UNIX ownership logic: listener FD and filesystem socket node have different inodes | 1 | Validate the bound path is `S_ISSOCK` and retain its own device/inode only for cleanup-time replacement detection. |
| PowerShell returned no response object when `Invoke-WebRequest` used `-OutFile`, causing header inspection to fail after synthesis | 1 | Validate the output file and use an in-memory response for metadata capture. |
| First review-hardening patch introduced a Rust delimiter error in the readiness match arm | 1 | Fix the arm to use a block and immediately rerun fmt/Clippy/tests. |

## Notes
- Re-read this plan before protocol and ownership decisions.
- Update findings.md after discovery and progress.md after each phase.
